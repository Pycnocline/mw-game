//! 底座燃料熔炉：不依赖工厂玩法包或电网，按世界坐标惰性创建，
//! 严格使用模拟整数毫秒增量（`t.to - t.from`）推进，完全不受天空时钟影响。

use crate::dropped::Dropped;
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// 熔炉方块名。
pub const FURNACE_BLOCK: &str = "base:furnace";
/// 输入槽数量（支持单输入配方及如 `smelt_solar_slice` 的双输入配方）。
pub const FURNACE_INPUTS: usize = 2;
/// 燃料槽下标（扁平槽位 0..2 输入，2 燃料，3 输出）。
pub const FURNACE_FUEL_SLOT: usize = 2;
/// 输出槽下标。
pub const FURNACE_OUTPUT_SLOT: usize = 3;
/// 总槽位数。
pub const FURNACE_SLOTS: usize = 4;

/// 默认燃料燃烧时长表（毫秒）。不修改 `ItemDef` 模式。
pub fn fuel_burn_ms(key: &str) -> Option<u64> {
    match key {
        "coal" => Some(32_000),
        "charcoal" => Some(24_000),
        "log" | "log_birch" | "log_pine" | "log_steam" => Some(12_000),
        "plank" => Some(6_000),
        "stick" => Some(2_000),
        _ => None,
    }
}

/// 与背包共享附加数据句柄的熔炉槽。
pub type FurnaceStack = mw_items::ItemStack;

/// 单座底座燃料熔炉的完整运行态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Furnace {
    /// 两个输入槽。
    pub inputs: [Option<FurnaceStack>; FURNACE_INPUTS],
    /// 燃料槽。
    pub fuel: Option<FurnaceStack>,
    /// 输出槽。
    pub output: Option<FurnaceStack>,
    /// 当前剩余燃料燃烧时间（毫秒）。
    pub fuel_left_ms: u64,
    /// 当前燃烧那份燃料的初始时长（毫秒），供界面量表显示。
    pub fuel_max_ms: u64,
    /// 当前正在熔炼的配方标识；为空表示空闲。
    pub active_recipe: Option<String>,
    /// 当前熔炼进度（毫秒）。
    pub progress_ms: u64,
    /// 当前熔炼总耗时（毫秒）。
    pub duration_ms: u64,
}

impl Furnace {
    /// 创建一个空熔炉。
    pub fn new() -> Self {
        Self::default()
    }

    /// 读取扁平槽位（0/1 输入，2 燃料，3 输出）。
    pub fn slot(&self, idx: usize) -> Option<FurnaceStack> {
        match idx {
            0 => self.inputs[0],
            1 => self.inputs[1],
            FURNACE_FUEL_SLOT => self.fuel,
            FURNACE_OUTPUT_SLOT => self.output,
            _ => None,
        }
    }

    /// 覆盖扁平槽位，超出 `stack_limit` 或越界的部分原样返回。
    pub fn set_slot(
        &mut self,
        idx: usize,
        stack: Option<FurnaceStack>,
        stack_limit: u32,
    ) -> Option<FurnaceStack> {
        let limit = stack_limit.max(1);
        let target = match idx {
            0 => &mut self.inputs[0],
            1 => &mut self.inputs[1],
            FURNACE_FUEL_SLOT => &mut self.fuel,
            FURNACE_OUTPUT_SLOT => &mut self.output,
            _ => return stack,
        };
        let Some(s) = stack.filter(|s| s.count > 0) else {
            *target = None;
            return None;
        };
        let kept = match *target {
            Some(old) if old.same_kind(&s) && s.count <= old.count => s.count,
            _ => s.count.min(limit),
        };
        *target = Some(s.with_count(kept));
        (s.count > kept).then(|| s.with_count(s.count - kept))
    }

    /// 是否正在燃烧或有未完成的熔炼进度。
    pub fn is_active(&self) -> bool {
        self.fuel_left_ms > 0 || self.active_recipe.is_some()
    }

    /// 拆毁熔炉时掉落的全部物品（输入、燃料、输出）。
    pub fn drop_items(&self) -> Vec<(u32, u32)> {
        [self.inputs[0], self.inputs[1], self.fuel, self.output]
            .into_iter()
            .flatten()
            .filter(|s| s.count > 0)
            .map(|s| (s.item.0, s.count))
            .collect()
    }
}

/// 窗口与模拟钩子共用的熔炉句柄。
pub type SharedFurnace = Arc<RwLock<Furnace>>;

/// 当前世界已交互或从存档恢复的底座燃料熔炉集合。
pub struct Furnaces {
    pub(crate) guards: crate::container_edits::Guards,
    block: Option<BlockId>,
    entries: BTreeMap<BlockPos, SharedFurnace>,
}

impl Furnaces {
    /// 从方块注册表查找 `base:furnace`。
    pub fn new(registry: &dyn BlockRegistry) -> Self {
        Self {
            block: registry.lookup(FURNACE_BLOCK),
            entries: BTreeMap::new(),
            guards: Default::default(),
        }
    }

    /// 这一格是不是底座燃料熔炉方块。
    pub fn is_furnace(&self, world: &World, pos: BlockPos) -> bool {
        let Some(id) = self.block else {
            return false;
        };
        world.block(pos) == Some(id)
    }

    /// 取得这一格的熔炉句柄；方块是熔炉但尚未创建时惰性建立空熔炉。
    pub fn furnace_at(&mut self, world: &World, pos: BlockPos) -> Option<SharedFurnace> {
        if let Some(f) = self.entries.get(&pos) {
            return (!world.is_loaded(pos.chunk()) || self.is_furnace(world, pos))
                .then(|| f.clone());
        }
        if !self.is_furnace(world, pos) {
            return None;
        }
        let f = Arc::new(RwLock::new(Furnace::new()));
        self.guards.furnace(pos, &f);
        self.entries.insert(pos, f.clone());
        Some(f)
    }

    /// 只读查看已实例化的熔炉。
    pub fn peek(&self, pos: BlockPos) -> Option<SharedFurnace> {
        self.entries.get(&pos).cloned()
    }

    /// 已实例化的熔炉数量。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 当前是否没有任何已实例化的熔炉。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 推进全部熔炉 `dt_ms` 毫秒；返回是否有任意熔炉变化。
    pub fn step(&mut self, items: &ItemRegistry, recipes: &RecipeRegistry, dt_ms: u64) -> bool {
        if dt_ms == 0 || self.entries.is_empty() {
            return false;
        }
        let mut changed = false;
        for f in self.entries.values() {
            let mut guard = f.write().unwrap_or_else(|e| e.into_inner());
            changed |= guard.step(items, recipes, dt_ms);
        }
        changed
    }

    /// 方块变化时回收被拆毁或替换的熔炉，将输入/燃料/输出物品作为通用掉落返回。
    pub fn on_events(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        let mut drops = Vec::new();
        for event in events {
            let WorldEvent::BlockChanged { pos, .. } = *event else {
                continue;
            };
            if !self.entries.contains_key(&pos) {
                continue;
            }
            let block = crate::container_edits::after_events(world, events, pos);
            if self.block == block {
                continue;
            }
            let Some(f) = self.entries.remove(&pos) else {
                continue;
            };
            self.guards.remove_furnace(pos, &f);
            let items = f.read().unwrap_or_else(|e| e.into_inner()).drop_items();
            if !items.is_empty() {
                drops.push(Dropped {
                    pos,
                    items,
                    fluids: Vec::new(),
                });
            }
        }
        drops
    }

    pub(crate) fn entries(&self) -> &BTreeMap<BlockPos, SharedFurnace> {
        &self.entries
    }

    pub(crate) fn restore(&mut self, pos: BlockPos, furnace: Furnace) {
        let shared = Arc::new(RwLock::new(furnace));
        self.guards.furnace(pos, &shared);
        self.entries.insert(pos, shared);
    }
}
