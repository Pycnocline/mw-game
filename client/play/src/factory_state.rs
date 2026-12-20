//! 工厂玩法包运行态：把工业、管线、储罐、多方块结构与热力站点收归可选包状态。

mod residency;

use crate::chests::{ChestStack, Chests, SharedChest};
use crate::conduits::Conduits;
use crate::dropped::Dropped;
use crate::industry::Industry;
use crate::saving::Saving;
use crate::tanks::Tanks;
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_logistics::client::Shared;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_mod_logistics::site::ChestAccess;
use mw_mod_machine::{ThermalSite, Workshop};
use mw_mod_structure::{StructureSite, MINI_KILN};
use mw_save::StateStore;
use mw_world::{BlockPos, Registry, World};

/// 工厂热力站点在存档里的域名。
pub(crate) const THERMAL: &str = "workshop_thermal";
/// 冶炼炉的物料状态域；旧存档没有它，按没有在制货物读入。
pub(crate) const SMELTER_IO: &str = "workshop_smelter_io";

/// 把工厂包产出的掉落载荷转换为底座通用掉落类型。
pub(crate) fn into_base_drop(d: mw_machine::Dropped) -> Dropped {
    Dropped {
        pos: d.pos,
        items: d.items,
        fluids: d.fluids,
    }
}

/// 批量转换掉落载荷。
pub(crate) fn into_base_drops(drops: Vec<mw_machine::Dropped>) -> Vec<Dropped> {
    drops.into_iter().map(into_base_drop).collect()
}

/// 底座箱子句柄到物流 `ItemStore` 的零拷贝适配桥。
struct ChestBridge(SharedChest);

impl ItemStore for ChestBridge {
    fn give(&mut self, stack: Stack) -> u32 {
        self.0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .give(ChestStack::new(mw_items::ItemId(stack.item), stack.count))
    }

    fn take(&mut self, max: u32, filter: &dyn Fn(u32) -> bool) -> Option<Stack> {
        self.0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .take(max, filter)
            .map(|s| Stack {
                item: s.item.0,
                count: s.count,
            })
    }

    fn peek(&self, filter: &dyn Fn(u32) -> bool) -> Option<Stack> {
        self.0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .peek(filter)
            .map(|s| Stack {
                item: s.item.0,
                count: s.count,
            })
    }
}

/// 让工厂物品管网络直接借用底座 [`Chests`] 的包装器。
pub(crate) struct ChestsAdapter<'a>(pub &'a mut Chests);

impl ChestAccess for ChestsAdapter<'_> {
    fn is_chest_block(&self, world: &World, pos: BlockPos) -> bool {
        self.0.is_chest(world, pos)
    }

    fn chest_endpoint(
        &mut self,
        world: &World,
        pos: BlockPos,
    ) -> Option<(usize, Shared<dyn ItemStore>)> {
        let chest: SharedChest = self.0.chest_at(world, pos)?;
        let identity = std::sync::Arc::as_ptr(&chest) as *const () as usize;
        let bridged: Shared<dyn ItemStore> =
            std::sync::Arc::new(std::sync::RwLock::new(ChestBridge(chest)));
        Some((identity, bridged))
    }

    fn chest_identity(&self, pos: BlockPos) -> Option<usize> {
        self.0.identity_at(pos)
    }
}

/// 仅供 `mw-play` 工厂特性内部使用的完整工厂状态。
pub(crate) struct FactoryState {
    pub industry: Industry,
    pub conduits: Conduits,
    pub tanks: Tanks,
    pub structures: StructureSite,
    pub thermal: ThermalSite,
    pending: Option<residency::Pending>,
}

impl FactoryState {
    /// 用宿组装配好的物品与配方表建立工厂、管线、储罐、结构与热力站点。
    pub(crate) fn open(
        registry: &Registry,
        items: ItemRegistry,
        recipes: &RecipeRegistry,
        seed: i64,
        saving: Option<&Saving>,
    ) -> Result<(Self, u64), String> {
        let shop = Workshop::with_catalog(registry, items, recipes)?;
        let mut industry = Industry::from_workshop(shop).with_wells(seed);
        let mut conduits = Conduits::new(registry);
        let mut tanks = Tanks::new(registry);
        let mut pending = None;
        if let Some(s) = saving {
            let problems = s.with_store(|store| industry.load_state(store));
            pending = s.with_store(|store| {
                residency::Pending::read(store, &industry.shop.factory, problems.is_empty())
            })?;
            for problem in problems {
                eprintln!("存档里的工业状态读不出：{problem}");
            }
            for problem in s.with_store(|store| conduits.load_state(store)) {
                eprintln!("存档里的管线标签读不出：{problem}");
            }
            for problem in s.with_store(|store| tanks.load_state(store)) {
                eprintln!("存档里的储罐读不出：{problem}");
            }
        }
        let now = industry.wells.as_ref().map_or(0, |w| w.now_ms());
        industry.shop.factory.plant.advance_to(now)?;
        let mut thermal = ThermalSite::install(&mut industry.shop.factory, registry);
        thermal.bind_items(industry.items());
        // 冶炼结构蓝图（暂定布局）：方块表缺少它用到的方块时不装，旧宿主照常运行。
        let smelter = mw_mod_structure::smelter_blueprint(registry);
        let mut blueprints = vec![MINI_KILN];
        blueprints.extend(smelter.as_deref());
        let structures = StructureSite::new(registry, &blueprints)?;
        Ok((
            Self {
                industry,
                conduits,
                tanks,
                structures,
                thermal,
                pending,
            },
            now,
        ))
    }

    pub(crate) fn align(&mut self, now_ms: u64, store: &mut dyn StateStore) -> Result<(), String> {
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
        match store.read_state(SMELTER_IO) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.thermal.load_io(&bytes) {
                    eprintln!("存档里的冶炼物料状态读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的冶炼物料状态读取失败，已跳过：{e}"),
        }
        Ok(())
    }

    pub(crate) fn save_domains(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let mut failed = self.industry.save_state(store);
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
        failed.extend(self.conduits.save_state(store));
        failed.extend(self.tanks.save_state(store));
        failed
    }
}
