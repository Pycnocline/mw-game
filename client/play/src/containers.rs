//! 世界里的箱子：每个箱子方块一份物品存储，右键打开，拆掉时物品全部掉出。
//!
//! 箱子用物流库的 `Chest`，放在共享句柄里，窗口和管线拿到的是同一份。
//! 箱子在第一次被用到时才建（右键或管线接口），不用扫描区块。

use mw_logistics::client::Shared;
use mw_logistics::store::Chest;
use mw_machine::Dropped;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// 一个箱子的格数。
pub const CHEST_SLOTS: usize = 27;
/// 箱子方块的名字。
const CHEST_BLOCK: &str = "base:chest";

pub struct Containers {
    chest_block: Option<BlockId>,
    /// 每格最多放多少，取物品表里最大的堆叠，免得管线放进去的东西被截断。
    limit: u32,
    chests: BTreeMap<BlockPos, Shared<Chest>>,
}

impl Containers {
    pub fn new(registry: &dyn BlockRegistry, stack_limit: u32) -> Self {
        Self {
            chest_block: registry.lookup(CHEST_BLOCK),
            limit: stack_limit.max(1),
            chests: BTreeMap::new(),
        }
    }

    /// 这一格是不是箱子方块。
    pub fn is_chest(&self, world: &World, pos: BlockPos) -> bool {
        self.chest_block.is_some() && world.block(pos) == self.chest_block
    }

    /// 这一格箱子的存储。方块是箱子但还没建过存储时现建一个空的。
    pub fn chest_at(&mut self, world: &World, pos: BlockPos) -> Option<Shared<Chest>> {
        if let Some(c) = self.chests.get(&pos) {
            return Some(c.clone());
        }
        if !self.is_chest(world, pos) {
            return None;
        }
        let chest = Rc::new(RefCell::new(Chest::new(CHEST_SLOTS, self.limit)));
        self.chests.insert(pos, chest.clone());
        Some(chest)
    }

    /// 方块变化：箱子被拆掉或换成别的方块时，里面的东西全部掉出，一件不丢。
    pub fn on_events(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        let mut drops = Vec::new();
        for event in events {
            let WorldEvent::BlockChanged { pos, .. } = *event else {
                continue;
            };
            if self.is_chest(world, pos) || !self.chests.contains_key(&pos) {
                continue;
            }
            let Some(chest) = self.chests.remove(&pos) else {
                continue;
            };
            let items: Vec<(u32, u32)> = chest
                .borrow()
                .slots()
                .iter()
                .flatten()
                .map(|s| (s.item, s.count))
                .collect();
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

    pub(crate) fn chests(&self) -> &BTreeMap<BlockPos, Shared<Chest>> {
        &self.chests
    }

    pub(crate) fn restore(&mut self, pos: BlockPos, chest: Chest) {
        self.chests.insert(pos, Rc::new(RefCell::new(chest)));
    }

    pub(crate) fn limit(&self) -> u32 {
        self.limit
    }
}
