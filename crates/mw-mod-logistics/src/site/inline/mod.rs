//! 直插方块：过滤、调节、分配、配方过滤。
//!
//! 放行规则在 `mw_logistics::logistics_machine_covers_later`，本模块只做接线：记着哪些格子是
//! 直插方块、各自的设置，世界变了就重新找两端，再挂到工厂时钟上。方块是六向的：正面出货、
//! 背面进货；分配方块从背面进货，其余五面里接着箱子或机器的都是出口，按面序排。货只在两个
//! 存储之间一手交一手，放不下的退回来源，没有在途状态。

use super::containers::ChestAccess;
use mw_logistics::client::Shared;
use mw_machine::Factory;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

mod run;
mod save;

pub use run::{INLINE_INTERVAL_MS, REGULATOR_INTERVAL_MS};

const STEP: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];
/// 状态变体序号（北、东、南、西、上、下）对应的正面方向。
const FRONT: [[i32; 3]; 6] = [
    [0, 0, -1],
    [1, 0, 0],
    [0, 0, 1],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
];

/// 直插方块的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InlineKind {
    /// 过滤方块。
    Filter,
    /// 调节方块。
    Regulator,
    /// 分配方块。
    Splitter,
    /// 配方过滤方块。
    RecipeFilter,
}

const KINDS: [(&str, InlineKind); 4] = [
    ("base:inline_filter", InlineKind::Filter),
    ("base:inline_regulator", InlineKind::Regulator),
    ("base:inline_splitter", InlineKind::Splitter),
    ("base:inline_recipe_filter", InlineKind::RecipeFilter),
];

/// 一个直插方块的设置；用不上的字段保持空。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InlineCfg {
    /// 白名单物品编号，空表示全部放行（过滤与调节方块）。
    pub allow: Vec<u32>,
    /// 过滤方块的规则原文。有它时 `allow` 是宿主按规则判定出的全部物品，没有项数上限。
    pub rule: Option<String>,
    /// 调节方块每次放行的件数。
    pub counts: BTreeMap<u32, u32>,
    /// 分配方块各出口的份额，不足的出口按 1。
    pub shares: Vec<u8>,
}

/// 一台机器能做的配方：编号与它用到的物品。
pub type RecipeInputs = BTreeMap<u32, Vec<u32>>;

/// 世界里所有直插方块。
pub struct Inline {
    blocks: BTreeMap<BlockId, (InlineKind, u8)>,
    cells: BTreeSet<BlockPos>,
    cfg: BTreeMap<BlockPos, InlineCfg>,
    runs: Shared<run::RunSet>,
    item_count: u32,
    dirty: bool,
}

impl Inline {
    /// 把运行集挂到工厂时钟上。
    pub fn new(factory: &mut Factory, item_count: usize) -> Self {
        let runs: Shared<run::RunSet> = Arc::default();
        factory
            .plant
            .add_client(Box::new(run::SharedRuns(runs.clone())));
        Self {
            blocks: BTreeMap::new(),
            cells: BTreeSet::new(),
            cfg: BTreeMap::new(),
            runs,
            item_count: item_count as u32,
            dirty: false,
        }
    }

    /// 从方块表认出直插方块的各个朝向。
    pub fn bind_blocks(&mut self, registry: &dyn BlockRegistry) {
        for (name, kind) in KINDS {
            let Some(first) = registry.lookup(name) else {
                continue;
            };
            for i in 0..FRONT.len() as u8 {
                if let Some(id) = registry.variant(first, i) {
                    self.blocks.insert(id, (kind, i));
                }
            }
        }
    }

    /// 这一格上的直插方块种类。
    pub fn kind_at(&self, world: &World, pos: BlockPos) -> Option<InlineKind> {
        self.blocks.get(&world.block(pos)?).map(|b| b.0)
    }

    /// 一格的设置；没设过是默认值。
    pub fn cfg(&self, pos: BlockPos) -> InlineCfg {
        self.cfg.get(&pos).cloned().unwrap_or_default()
    }

    /// 设了规则的格子与规则原文，读档后宿主据此重新判定。
    pub fn rules(&self) -> Vec<(BlockPos, String)> {
        self.cfg
            .iter()
            .filter_map(|(&p, c)| Some((p, c.rule.clone()?)))
            .collect()
    }

    /// 记着的直插方块格。
    pub fn has(&self, pos: BlockPos) -> bool {
        self.cells.contains(&pos)
    }

    /// 记着的种类：设置入口只收到位置时用。
    pub fn known_kind(&self, pos: BlockPos) -> Option<InlineKind> {
        self.runs
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .kinds
            .get(&pos)
            .copied()
    }

    /// 换掉一格的设置。
    pub fn set(&mut self, pos: BlockPos, cfg: InlineCfg) {
        self.cfg.insert(pos, cfg);
        self.dirty = true;
    }

    /// 世界事件：新放的直插方块记下来，它和邻格有变化就重新找两端。
    pub fn note(&mut self, events: &[WorldEvent]) {
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    if self.blocks.contains_key(&new) {
                        self.cells.insert(pos);
                        self.dirty = true;
                    }
                    let near = std::iter::once(pos).chain(STEP.iter().map(|s| pos.offset(*s)));
                    self.dirty |= near.into_iter().any(|p| self.has(p));
                }
                WorldEvent::ChunkLoaded(_) => self.dirty |= !self.cells.is_empty(),
                _ => {}
            }
        }
    }

    /// 重新找两端。已经不是直插方块的格子连设置一起清掉，没载入的区块留着不动。
    /// `recipes` 给出某格机器能做的配方，配方过滤用。
    pub fn rebuild<C: ChestAccess>(
        &mut self,
        world: &World,
        factory: &Factory,
        chests: &mut C,
        recipes: &dyn Fn(BlockPos) -> RecipeInputs,
    ) {
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        let blocks = &self.blocks;
        let gone: Vec<BlockPos> = self
            .cells
            .iter()
            .filter(|&&p| world.block(p).is_some_and(|id| !blocks.contains_key(&id)))
            .copied()
            .collect();
        for pos in gone {
            self.cells.remove(&pos);
            self.cfg.remove(&pos);
        }
        self.rebuild_runs(world, factory, chests, recipes);
    }
}
