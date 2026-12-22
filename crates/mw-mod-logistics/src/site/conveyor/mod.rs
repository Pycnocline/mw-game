//! 世界里的传送带与机械臂。
//!
//! 搬运规则在 [`mw_logistics::conveyor`]，本模块只做接线：按方块事件记下格子和朝向，
//! 给两头的箱子、机器开句柄（与直插方块相同），挂到工厂时钟上，拆掉时交还带上的货。
//! 哪些格子被传动直接碰到由宿主经 [`Conveyor::power`] 告诉它。

use super::containers::ChestAccess;
use super::endpoint::{open_device, open_store};
use mw_logistics::client::Shared;
use mw_logistics::conveyor::Cell;
use mw_machine::{Dropped, Factory};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, ChunkPos, World, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

mod dig;
mod run;
mod save;
mod view;

/// 状态变体序号对应的货物去向：背对放下它的玩家。
const DIRS: [[i32; 3]; 4] = [[0, 0, 1], [-1, 0, 0], [0, 0, -1], [1, 0, 0]];
const NEAR: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];
/// （方块名，是不是机械臂，是不是采石机）。
const KINDS: [(&str, bool, bool); 3] = [
    ("base:conveyor", false, false),
    ("base:robot_arm", true, false),
    ("base:quarry", true, true),
];

/// 世界里所有传送带、机械臂与采石机。
pub struct Conveyor {
    blocks: BTreeMap<BlockId, (bool, bool, u8)>,
    /// 采石机挖得动的方块和挖出的物品键。
    ground: BTreeMap<BlockId, &'static str>,
    shared: Shared<run::RunSet>,
    item_count: u32,
    dirty: bool,
}

impl Conveyor {
    /// 把运行集挂到工厂时钟上。
    pub fn new(factory: &mut Factory, item_count: usize) -> Self {
        let shared: Shared<run::RunSet> = Arc::default();
        factory
            .plant
            .add_client(Box::new(run::SharedRuns(shared.clone())));
        Self {
            blocks: BTreeMap::new(),
            ground: BTreeMap::new(),
            shared,
            item_count: item_count as u32,
            dirty: false,
        }
    }

    /// 从方块表认出传送带和机械臂的各个朝向。
    pub fn bind_blocks(&mut self, registry: &dyn BlockRegistry) {
        self.ground = dig::ground(registry);
        for (name, arm, digs) in KINDS {
            let Some(first) = registry.lookup(name) else {
                continue;
            };
            for i in 0..DIRS.len() as u8 {
                if let Some(id) = registry.variant(first, i) {
                    self.blocks.insert(id, (arm, digs, i));
                }
            }
        }
    }

    /// 一格传送带或机械臂现在的样子。
    pub fn cell(&self, pos: BlockPos) -> Option<Cell> {
        self.read().cells.get(&pos).copied()
    }

    /// 一个都没有时宿主不必算传动。
    pub fn is_empty(&self) -> bool {
        self.read().cells.is_empty()
    }

    /// 宿主给出传动直接碰到的格子。
    pub fn power(&mut self, direct: &BTreeSet<BlockPos>) {
        self.write().power(direct);
    }

    /// 这个方块是不是传送带或机械臂。
    pub fn is_block(&self, block: BlockId) -> bool {
        self.blocks.contains_key(&block)
    }

    /// 世界事件：记下放置和朝向，拆掉的格子把带上的货交还。
    pub fn note(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        let mut back = Vec::new();
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    back.extend(self.place(pos, new));
                    let near = NEAR.iter().map(|s| pos.offset(*s));
                    let set = self.read();
                    let touched = near.into_iter().any(|p| set.cells.contains_key(&p));
                    drop(set);
                    self.dirty |= touched;
                }
                WorldEvent::ChunkLoaded(c) => back.extend(self.load_chunk(world, c)),
                _ => {}
            }
        }
        back
    }

    /// 让一格的记录与方块一致。
    fn place(&mut self, pos: BlockPos, block: BlockId) -> Option<Dropped> {
        let mut set = self.write();
        let (changed, back) = match self.blocks.get(&block) {
            Some(&(arm, digs, i)) => {
                let dir = DIRS[usize::from(i)];
                let cell = set.cells.entry(pos).or_insert(Cell::new(arm, dir));
                (cell.arm, cell.digs, cell.dir) = (arm, digs, dir);
                (true, None)
            }
            None => match set.cells.remove(&pos) {
                Some(cell) => (true, run::dropped(pos, &cell)),
                None => (false, None),
            },
        };
        drop(set);
        self.dirty |= changed;
        back
    }

    /// 区块载入时按实际方块对一遍：载入前放下或拆掉的格子不会有改动事件。
    fn load_chunk(&mut self, world: &World, c: ChunkPos) -> Vec<Dropped> {
        self.dirty |= !self.is_empty();
        let Some(chunk) = world.chunk(c) else {
            return Vec::new();
        };
        let has = chunk.palette().iter().any(|b| self.blocks.contains_key(b));
        let stale: Vec<BlockPos> = {
            let set = self.read();
            set.cells
                .keys()
                .copied()
                .filter(|p| p.chunk() == c)
                .collect()
        };
        if !has && stale.is_empty() {
            return Vec::new();
        }
        let origin = c.origin();
        let found = chunk.iter().filter(|(_, b)| self.blocks.contains_key(b));
        let cells: Vec<(BlockPos, BlockId)> = found
            .map(|(l, b)| (origin.offset([l.x.into(), l.y.into(), l.z.into()]), b))
            .chain(stale.into_iter().filter_map(|p| Some((p, world.block(p)?))))
            .collect();
        cells
            .into_iter()
            .filter_map(|(pos, block)| self.place(pos, block))
            .collect()
    }

    /// 重新给两头开句柄。没载入的区块里的格子连同货一起留着。
    pub fn rebuild<C: ChestAccess>(&mut self, world: &World, factory: &Factory, chests: &mut C) {
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        let ends: Vec<(BlockPos, BlockPos, bool)> = {
            let set = self.read();
            let outside = |p: BlockPos| !set.cells.contains_key(&p);
            set.cells
                .iter()
                .filter(|(&p, _)| world.block(p).is_some())
                .flat_map(|(&p, c)| {
                    let take =
                        (c.arm && !c.digs && outside(c.back(p))).then(|| (p, c.back(p), true));
                    let give = outside(c.front(p)).then(|| (p, c.front(p), false));
                    take.into_iter().chain(give)
                })
                .collect()
        };
        let mut stores = run::Stores::default();
        for (at, end, source) in ends {
            let from = source.then_some(self.item_count);
            let store = open_store(factory, chests, world, end, at, from)
                .or_else(|| open_device(chests, world, end, at));
            if let Some(store) = store {
                stores.insert((at, end), store);
            }
        }
        self.write().stores = stores;
    }

    fn read(&self) -> std::sync::RwLockReadGuard<'_, run::RunSet> {
        self.shared.read().unwrap_or_else(|e| e.into_inner())
    }

    fn write(&self) -> std::sync::RwLockWriteGuard<'_, run::RunSet> {
        self.shared.write().unwrap_or_else(|e| e.into_inner())
    }
}
