//! 工厂玩法包运行态：把工业、管线、储罐、多方块结构与热力站点收归可选包状态。

use crate::blueprints::structure_blueprints;
use crate::domains::{load_domain, PLANT_HALLS, POWERPLANTS, SMELTER_IO, STORAGE, THERMAL};
use crate::industry::Industry;
use crate::meter_log::MeterLog;
use crate::outage::OutageSite;
use crate::source::Source;
use crate::{residency, structure_shapes};
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_mod_endgame_site::{DrillSite, EndgameSite, ResolverSite, VaultSite};
use mw_mod_logistics::site::{Conduits, Tanks};
use mw_mod_machine::{ThermalSite, Workshop};
use mw_mod_plant::PlantFactory;
use mw_mod_powerplant::{Ids, PowerPlantSite};
use mw_mod_storage::{PumpedSite, StorageSite};
use mw_mod_structure::StructureSite;
use mw_save::{DirStore, StateStore};
use mw_world::{BlockId, BlockPos, Registry};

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
    /// 抽水蓄能站。
    pub pumped: PumpedSite,
    /// 终局设备（微粒收集器）。
    pub endgame: EndgameSite,
    /// 机房控制器位置。
    pub(crate) compute: crate::compute::ComputeRooms,
    /// 分层储能塔。
    pub vault_towers: VaultSite,
    /// 恒星熔炉。
    pub star_forges: mw_mod_endgame_site::StarForgeSite,
    /// 天体解析炉。
    pub resolvers: ResolverSite,
    /// 批量钻机。
    pub drills: DrillSite,
    /// 并行熔炉：成形的控制器整批熔炼。
    pub bulk_furnaces: mw_mod_endgame_site::BulkFurnaceSite,
    /// 压板线：排成线的压板机整批压。
    pub press_lines: mw_mod_machine::PressLineSite,
    /// 断电记录仪。
    pub(crate) outage: OutageSite,
    /// 电网计量表的时段累计。
    pub(crate) meter_log: MeterLog,
    /// 站点型玩法模块（实验室、蜂场等）的宿主，装配后才有。
    pub sites: Option<crate::SiteHost>,
    /// 监控探头接在电网上的用电口，放下第一个探头时才挂上。
    pub(crate) camera_loads: crate::camera_power::CameraLoads,
    pub(crate) site_loads: crate::camera_power::CameraLoads,
    /// 工厂钟比世界钟多出的毫秒数，见 `circuit_link`。
    pub(crate) circuit_ahead: i64,
    pending: Option<residency::Pending>,
    /// 工场位置索引上次写出或读入的页。
    site_pages: mw_save::paged::PageLedger,
    /// 读档时按存下的形状接回来的结构，等设备状态读回后接手。
    pub(crate) recalled: Vec<(BlockPos, BlockId)>,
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
        match store {
            Some(store) => Self::open_from(registry, items, recipes, seed, Source::Dir(store)),
            None => Self::open_from(registry, items, recipes, seed, Source::Empty),
        }
    }

    /// 从任意存储开厂（网页预演用）。不恢复区块索引，宿主喂回工厂方块后调用 [`Self::align`]。
    pub fn open_restored(
        registry: &Registry,
        items: ItemRegistry,
        recipes: &RecipeRegistry,
        seed: i64,
        store: &mut dyn StateStore,
    ) -> Result<(Self, u64), String> {
        Self::open_from(registry, items, recipes, seed, Source::Plain(store))
    }

    fn open_from(
        registry: &Registry,
        items: ItemRegistry,
        recipes: &RecipeRegistry,
        seed: i64,
        mut source: Source<'_>,
    ) -> Result<(Self, u64), String> {
        let shop = Workshop::with_catalog(registry, items, recipes)?;
        let mut industry = Industry::from_workshop(shop).with_wells(seed);
        industry.register_remote_use();
        industry.register_switch_use();
        industry.register_diode_use();
        industry.register_priority_use(registry);
        industry.register_creative_use();
        industry.inline.bind_blocks(registry);
        industry.conveyor.bind_blocks(registry);
        industry.controllers.bind_blocks(registry);
        let mut conduits = Conduits::new(registry);
        let mut tanks = Tanks::new(registry);
        let mut frequencies = crate::frequency::Frequencies::new(registry);
        let mut pending = None;
        let mut site_pages = Default::default();
        if let Some(store) = source.state() {
            frequencies.load(store, industry.items())?;
            let problems = industry.load_state(store);
            let ok = problems.is_empty();
            for problem in problems {
                eprintln!("存档里的工业状态读不出：{problem}");
            }
            for problem in conduits.load_state(store) {
                eprintln!("存档里的管线标签读不出：{problem}");
            }
            for problem in tanks.load_state(store) {
                eprintln!("存档里的储罐读不出：{problem}");
            }
            if let Source::Dir(dir) = &source {
                pending =
                    residency::Pending::read(dir, &industry.shop.factory, ok, &mut site_pages)?;
            }
        }
        let now = industry.wells.as_ref().map_or(0, |w| w.now_ms());
        industry.shop.factory.plant.advance_to(now)?;
        let mut thermal = ThermalSite::install(&mut industry.shop.factory, registry);
        thermal.bind_items(industry.items());
        let blueprints = structure_blueprints(registry);
        let blueprints: Vec<&str> = blueprints.iter().map(String::as_str).collect();
        let mut structures = StructureSite::new(registry, &blueprints)?;
        structures.add_star_forge(registry);
        let recalled = match &source {
            Source::Dir(dir) => structure_shapes::recall(&mut structures, dir),
            _ => Vec::new(),
        };
        let ids = Ids::resolve(
            |k| industry.items().id(k).map(|i| i.0),
            |k| industry.shop.fluid_id(k),
        );
        let powerplants = PowerPlantSite::install(&mut industry.shop.factory, registry, ids);
        let pumped = PumpedSite::install(&mut industry.shop.factory, registry);
        let endgame = EndgameSite::install(&mut industry.shop.factory, registry);
        let catalog = crate::plants::catalog(registry, &industry);
        let plant = PlantFactory::install(&mut industry.shop.factory, catalog);
        let resolvers = crate::endgame_state::install_resolvers(&mut industry, registry);
        let drills = crate::endgame_state::install_drills(&mut industry, registry);
        let star_forges = crate::endgame_state::install_star_forges(&mut industry, registry);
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
                pumped,
                endgame,
                compute: crate::compute::ComputeRooms::new(registry),
                vault_towers: VaultSite::new(registry),
                resolvers,
                drills,
                bulk_furnaces: mw_mod_endgame_site::BulkFurnaceSite::new(registry),
                press_lines: mw_mod_machine::PressLineSite::new(registry),
                star_forges,
                outage: OutageSite::new(registry),
                meter_log: MeterLog::default(),
                sites: None,
                camera_loads: Default::default(),
                site_loads: crate::camera_power::CameraLoads::skipping(crate::site_power::SEQ_BASE),
                circuit_ahead: 0,
                pending,
                site_pages,
                recalled,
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
        load_domain(store, THERMAL, "热力状态", |b| {
            self.thermal.load(b, now_ms)
        });
        load_domain(store, POWERPLANTS, "发电设备状态", |b| {
            for why in self.powerplants.load(b)? {
                eprintln!("存档里有一台发电设备读不出，只跳过这台：{why}");
            }
            Ok(())
        });
        load_domain(store, PLANT_HALLS, "厂房状态", |b| {
            self.plant.site.load(b)
        });
        load_domain(store, STORAGE, "储能阵列状态", |b| {
            self.storage.load(b)
        });
        self.load_endgame(store);
        self.load_outage(store);
        self.load_meters(store);
        self.load_pumped(store);
        if let Some(sites) = &mut self.sites {
            if let Err(e) = sites.load(store) {
                eprintln!("存档里的站点状态读不出，已跳过：{e}");
            }
        }
        load_domain(store, SMELTER_IO, "冶炼物料状态", |b| {
            self.thermal.load_io(b)
        });
        self.resume_structures();
        self.vacuum.restore(store)
    }

    /// 保存全部工厂域，返回失败的域与原因。
    pub fn save_domains(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let mut failed = self.industry.save_state(store);
        if let Err(e) = self.vacuum.persist(store) {
            failed.push(e);
        }
        if let Err(e) = residency::save(&self.industry.shop.factory, store, &mut self.site_pages) {
            failed.push(e);
        }
        if let Err(e) = structure_shapes::save(&self.structures, store) {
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
        self.save_endgame(store, &mut failed);
        self.save_outage(store, &mut failed);
        self.save_meters(store, &mut failed);
        self.save_pumped(store, &mut failed);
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
