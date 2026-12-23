//! 底座运行态：只包含物品表、配方表、箱子与掉落物，不引用任何工厂或库网类型。

use crate::chests::Chests;
use crate::furnaces::Furnaces;
use crate::loose::Loose;
use crate::saving::Saving;
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_world::BlockRegistry;
use std::sync::Arc;

/// 底座箱子模块在本地调度中的标识。
pub const CHESTS_ID: &str = "base:chests";
/// 底座熔炉模块在本地调度中的标识。
pub const FURNACES_ID: &str = "base:furnaces";

/// 底座在无工厂、无库网场景下的只读摘要。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseSnapshot {
    /// 当前模拟时钟（毫秒）。
    pub now_ms: u64,
    /// 已实例化的箱子数量。
    pub chests: usize,
    /// 已实例化的熔炉数量。
    pub furnaces: usize,
    /// 世界地面上掉落物总件数。
    pub loose_items: u64,
}

/// 可玩端底座拥有的唯一状态。
pub(crate) struct BaseState {
    pub items: Arc<ItemRegistry>,
    pub recipes: Arc<RecipeRegistry>,
    pub disposals: mw_mod_containers::disposal::Disposals,
    pub chests: Chests,
    /// 容器归属与锁。玩家动作每次都要读，单独放，不跟着箱子表走。
    pub locks: mw_mod_containers::Locks,
    pub furnaces: Furnaces,
    /// 被信号停住的漏斗，由电路每次推进后写入。
    pub hopper_stops: crate::hopper::Stops,
    /// 此刻对上的对接口（发货口，收货口），由载具每帧写入。
    pub docks: Vec<([i32; 3], [i32; 3])>,
    /// 等着合成器处理的上升沿。
    pub crafter_pulses: crate::hopper::Pulses,
    pub loose: Loose,
}

impl BaseState {
    /// 用已装配好的物品与配方表初始化底座状态，有存档时恢复箱子、熔炉和掉落物。
    pub(crate) fn open(
        registry: &dyn BlockRegistry,
        items: ItemRegistry,
        recipes: RecipeRegistry,
        mut saving: Option<&mut Saving>,
    ) -> Result<Self, String> {
        let items = Arc::new(items);
        let recipes = Arc::new(recipes);
        let mut chests = Chests::new(registry, items.clone());
        chests.pairs = crate::chests_convert::pairs(&recipes);
        let mut furnaces = Furnaces::new(registry);
        furnaces.guards = chests.guards.clone();
        #[cfg(feature = "factory")]
        {
            let rules = mw_mod_containers::FurnaceRules::new(&items, &recipes);
            furnaces.device_rules = Some((items.clone(), Arc::new(rules)));
        }
        let mut disposals = Default::default();
        let mut locks = Default::default();
        if let Some(saving) = saving.as_deref_mut() {
            crate::container_migration::load(
                saving,
                registry,
                &mut chests,
                &mut locks,
                &mut furnaces,
            )?;
            use mw_mod_containers::disposal::{Disposals, DISPOSAL_STATE};
            if let Some(data) = saving.with_store(|store| {
                crate::container_migration::read(store, &saving.dir, DISPOSAL_STATE)
            })? {
                disposals = Disposals::decode(&data, &items)?;
            }
        }
        let loose = Loose::open(saving.as_deref(), items.clone());
        Ok(Self {
            items,
            recipes,
            disposals,
            chests,
            locks,
            furnaces,
            hopper_stops: Default::default(),
            docks: Default::default(),
            crafter_pulses: Default::default(),
            loose,
        })
    }

    /// 生成只读底座快照。
    pub(crate) fn snapshot(&self, now_ms: u64) -> BaseSnapshot {
        BaseSnapshot {
            now_ms,
            chests: self.chests.len(),
            furnaces: self.furnaces.len(),
            loose_items: self.loose.all().iter().map(|d| u64::from(d.count)).sum(),
        }
    }
}
