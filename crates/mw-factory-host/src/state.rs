//! 工厂玩法包运行态：把工业、管线、储罐、多方块结构与热力站点收归可选包状态。

use crate::industry::Industry;
use crate::outage::OutageSite;
use crate::residency;
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_mod_endgame_site::{EndgameSite, VaultSite};
use mw_mod_logistics::site::Conduits;
use mw_mod_logistics::site::Tanks;
use mw_mod_machine::{ThermalSite, Workshop};
use mw_mod_plant::PlantFactory;
use mw_mod_powerplant::{Ids, PowerPlantSite};
use mw_mod_storage::StorageSite;
use mw_mod_structure::{kiln_blueprint_json, StructureSite};
use mw_save::{DirStore, StateStore};
use mw_world::Registry;

/// 宿主要跟踪的全部多方块蓝图：窑体、冶炼、大型发电设备与阵列存储，方块表缺方块的不装。
///
/// 服务端、单机与联机客户端（只用它认出成形结构来画整体模型）共用这一份。
pub fn structure_blueprints(registry: &Registry) -> Vec<String> {
    let mut out = vec![kiln_blueprint_json()];
    // 冶炼结构蓝图（暂定布局）：方块表缺少它用到的方块时不装，旧宿主照常运行。
    out.extend(mw_mod_structure::smelter_blueprint(registry));
    // 大型发电设备蓝图（暂定布局）：同样只装方块表里齐全的。
    out.extend(PowerPlantSite::blueprints(registry));
    out.extend(StorageSite::blueprint(registry));
    out.extend(VaultSite::blueprint(registry));
    out
}

/// 工厂热力站点在存档里的域名。
pub const THERMAL: &str = "workshop_thermal";
/// 冶炼炉的物料状态域；旧存档没有它，按没有在制货物读入。
pub const SMELTER_IO: &str = "workshop_smelter_io";
/// 大型发电设备（焚烧炉等）的状态域；旧存档没有它，按没有设备读入。
pub const POWERPLANTS: &str = "workshop_powerplants";

/// 巨型工厂厂房域。
pub const PLANT_HALLS: &str = "workshop_plant_halls";
/// 储能阵列的存量域；旧存档没有它，按没有阵列读入。
pub const STORAGE: &str = "workshop_storage";

/// 终局设备（微粒收集器）的状态域；旧存档没有它，按没有设备读入。
pub const ENDGAME_SITE: &str = "workshop_endgame_site";

/// 分层储能塔的存量域；旧存档没有它，按没有塔读入。
pub const VAULT_TOWER: &str = "workshop_vault_tower";

/// 完整工厂状态：单机与独立服务端共用，宿主只负责喂世界事件、推进时间与存取域。
pub struct FactoryState {
    /// 机器、电网与井口。
    pub industry: Industry,
    /// 吸物箱的拍期与名单。物品只由宿主的容器域保管。
    pub vacuum: crate::VacuumSite,
    /// 管线标签。
    pub conduits: Conduits,
    /// 储罐。
    pub tanks: Tanks,
    /// 同频箱入口与各玩家的私人库存。
    pub(crate) frequencies: crate::frequency::Frequencies,
    /// 多方块结构。
    pub structures: StructureSite,
    /// 热力站点。
    pub thermal: ThermalSite,
    /// 大型多方块发电设备。
    pub powerplants: PowerPlantSite,
    /// 巨型工厂厂房。
    pub(crate) plant: PlantFactory,
    /// 报警灯与蜂鸣器。
    pub alarms: crate::alarms::Alarms,
    /// 储能阵列。
    pub storage: StorageSite,
    /// 终局设备（微粒收集器）。
    pub endgame: EndgameSite,
    /// 机房控制器位置。
    pub(crate) compute: crate::compute::ComputeRooms,
    /// 分层储能塔。
    pub vault_towers: VaultSite,
    /// 断电记录仪。
    pub(crate) outage: OutageSite,
    /// 站点型玩法模块（实验室、蜂场等）的宿主，装配后才有。
    pub sites: Option<crate::SiteHost>,
    /// 监控探头接在电网上的用电口，放下第一个探头时才挂上。
    pub(crate) camera_loads: crate::camera_power::CameraLoads,
    pending: Option<residency::Pending>,
}

impl FactoryState {
    /// 用宿组装配好的物品与配方表建立工厂、管线、储罐、结构与热力站点。
    pub fn open(
        registry: &Registry,
        items: ItemRegistry,
        recipes: &RecipeRegistry,
        seed: i64,
        store: Option<&mut DirStore>,
    ) -> Result<(Self, u64), String> {
        let shop = Workshop::with_catalog(registry, items, recipes)?;
        let mut industry = Industry::from_workshop(shop).with_wells(seed);
        industry.register_remote_use();
        industry.register_switch_use();
        industry.register_diode_use();
        industry.register_creative_use();
        industry.inline.bind_blocks(registry);
        let mut conduits = Conduits::new(registry);
        let mut tanks = Tanks::new(registry);
        let mut frequencies = crate::frequency::Frequencies::new(registry);
        let mut pending = None;
        if let Some(store) = store {
            frequencies.load(store, industry.items())?;
            let problems = industry.load_state(store);
            pending = residency::Pending::read(store, &industry.shop.factory, problems.is_empty())?;
            for problem in problems {
                eprintln!("存档里的工业状态读不出：{problem}");
            }
            for problem in conduits.load_state(store) {
                eprintln!("存档里的管线标签读不出：{problem}");
            }
            for problem in tanks.load_state(store) {
                eprintln!("存档里的储罐读不出：{problem}");
            }
        }
        let now = industry.wells.as_ref().map_or(0, |w| w.now_ms());
        industry.shop.factory.plant.advance_to(now)?;
        let mut thermal = ThermalSite::install(&mut industry.shop.factory, registry);
        thermal.bind_items(industry.items());
        let blueprints = structure_blueprints(registry);
        let blueprints: Vec<&str> = blueprints.iter().map(String::as_str).collect();
        let structures = StructureSite::new(registry, &blueprints)?;
        let ids = Ids::resolve(
            |k| industry.items().id(k).map(|i| i.0),
            |k| industry.shop.fluid_id(k),
        );
        let powerplants = PowerPlantSite::install(&mut industry.shop.factory, registry, ids);
        let endgame = EndgameSite::install(&mut industry.shop.factory, registry);
        let catalog = crate::plant_catalog::catalog(registry, &industry);
        let plant = PlantFactory::install(&mut industry.shop.factory, catalog);
        Ok((
            Self {
                industry,
                vacuum: crate::VacuumSite::new(registry),
                conduits,
                tanks,
                frequencies,
                structures,
                thermal,
                powerplants,
                plant,
                alarms: crate::alarms::Alarms::new(registry),
                storage: StorageSite::new(registry),
                endgame,
                compute: crate::compute::ComputeRooms::new(registry),
                vault_towers: VaultSite::new(registry),
                outage: OutageSite::new(registry),
                sites: None,
                camera_loads: Default::default(),
                pending,
            },
            now,
        ))
    }

    /// 读档后对齐时钟，把停放的库存、热力与冶炼物料装回。
    pub fn align(&mut self, now_ms: u64, store: &mut dyn StateStore) -> Result<(), String> {
        if let Err(e) = self.industry.shop.factory.plant.advance_to(now_ms) {
            eprintln!("存档里的工厂时钟推进失败，已跳过：{e}");
        }
        if let Some(pending) = self.pending.take() {
            pending.install(&mut self.industry.shop.factory);
        }
        if let Some(wells) = &self.industry.wells {
            wells.settle_to(now_ms);
        }
        if let Err(e) = self.industry.load_transit(store) {
            eprintln!("存档里的管线在途状态读不出，已跳过：{e}");
        }
        match store.read_state(THERMAL) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.thermal.load(&bytes, now_ms) {
                    eprintln!("存档里的热力状态读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的热力状态读取失败，已跳过：{e}"),
        }
        match store.read_state(POWERPLANTS) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.powerplants.load(&bytes) {
                    eprintln!("存档里的发电设备状态读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的发电设备状态读取失败，已跳过：{e}"),
        }
        match store.read_state(PLANT_HALLS) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.plant.site.load(&bytes) {
                    eprintln!("存档里的厂房状态读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的厂房状态读取失败，已跳过：{e}"),
        }
        match store.read_state(STORAGE) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.storage.load(&bytes) {
                    eprintln!("存档里的储能阵列状态读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的储能阵列状态读取失败，已跳过：{e}"),
        }
        match store.read_state(ENDGAME_SITE) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.endgame.load(&bytes) {
                    eprintln!("存档里的终局设备状态读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的终局设备状态读取失败，已跳过：{e}"),
        }
        match store.read_state(VAULT_TOWER) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.vault_towers.load(&bytes) {
                    eprintln!("存档里的储能塔状态读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的储能塔状态读取失败，已跳过：{e}"),
        }
        self.load_outage(store);
        if let Some(sites) = &mut self.sites {
            if let Err(e) = sites.load(store) {
                eprintln!("存档里的站点状态读不出，已跳过：{e}");
            }
        }
        match store.read_state(SMELTER_IO) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.thermal.load_io(&bytes) {
                    eprintln!("存档里的冶炼物料状态读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的冶炼物料状态读取失败，已跳过：{e}"),
        }
        self.vacuum.restore(store)
    }

    /// 保存全部工厂域，返回失败的域与原因。
    pub fn save_domains(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let mut failed = self.industry.save_state(store);
        if let Err(e) = self.vacuum.persist(store) {
            failed.push(e);
        }
        if let Err(e) = residency::save(&self.industry.shop.factory, store) {
            failed.push(e);
        }
        if let Err(e) = self.industry.save_transit(store) {
            failed.push(e);
        }
        if let Err(e) = store.write_state(THERMAL, &self.thermal.save(self.industry.now_ms())) {
            failed.push(format!("{THERMAL}：{e}"));
        }
        if let Err(e) = store.write_state(SMELTER_IO, &self.thermal.save_io()) {
            failed.push(format!("{SMELTER_IO}：{e}"));
        }
        let plants = self.powerplants.save(&self.industry.shop.factory);
        if let Err(e) = store.write_state(POWERPLANTS, &plants) {
            failed.push(format!("{POWERPLANTS}：{e}"));
        }
        if let Err(e) = store.write_state(PLANT_HALLS, &self.plant.site.save()) {
            failed.push(format!("{PLANT_HALLS}：{e}"));
        }
        let array = self.storage.save(&self.industry.shop.factory);
        if let Err(e) = store.write_state(STORAGE, &array) {
            failed.push(format!("{STORAGE}：{e}"));
        }
        let endgame = self.endgame.save(&self.industry.shop.factory);
        if let Err(e) = store.write_state(ENDGAME_SITE, &endgame) {
            failed.push(format!("{ENDGAME_SITE}：{e}"));
        }
        let towers = self.vault_towers.save(&self.industry.shop.factory);
        if let Err(e) = store.write_state(VAULT_TOWER, &towers) {
            failed.push(format!("{VAULT_TOWER}：{e}"));
        }
        self.save_outage(store, &mut failed);
        if let Some(sites) = &self.sites {
            if let Err(e) = sites.save(store) {
                failed.push(e);
            }
        }
        failed.extend(self.conduits.save_state(store));
        failed.extend(self.tanks.save_state(store));
        if let Err(e) = self.frequencies.save(store, self.industry.items()) {
            failed.push(format!("同频库存：{e}"));
        }
        failed
    }
}
