//! 占好几格的机器：哪些格子属于它，从任意一格都能找到它。
//!
//! 格子由主格方块推出来，不看世界里的占位方块，所以占位格所在的区块没载入也不影响接线。

use crate::entities::BlockEntities;
use crate::factory::Factory;
use mw_world::{BlockId, BlockPos, BlockRegistry, Body};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 主格以外各格相对主格的偏移。
type Cells = Arc<[[i32; 3]]>;

#[derive(Default)]
pub(crate) struct Bodies {
    kinds: BTreeMap<BlockId, Cells>,
    /// 已放下的多格机器：主格到各格偏移。
    placed: BTreeMap<BlockPos, Cells>,
    /// 其余各格到主格。
    home: BTreeMap<BlockPos, BlockPos>,
}

impl Bodies {
    /// 主格 `pos` 换成了 `block`；不是多格机器就只清掉旧的。
    pub(crate) fn set(&mut self, pos: BlockPos, block: BlockId) {
        for off in self.placed.remove(&pos).iter().flat_map(|c| c.iter()) {
            let at = pos.offset(*off);
            if self.home.get(&at) == Some(&pos) {
                self.home.remove(&at);
            }
        }
        if let Some(cells) = self.kinds.get(&block) {
            self.home
                .extend(cells.iter().map(|off| (pos.offset(*off), pos)));
            self.placed.insert(pos, cells.clone());
        }
    }

    /// `pos` 这一格所属机器的主格；不是占位格时为空。
    pub(crate) fn home(&self, pos: BlockPos) -> Option<BlockPos> {
        self.home.get(&pos).copied()
    }

    /// 主格 `home` 的机器的其余各格，按偏移升序。
    pub(crate) fn cells(&self, home: BlockPos) -> impl Iterator<Item = BlockPos> + '_ {
        let cells = self.placed.get(&home).into_iter().flat_map(|c| c.iter());
        cells.map(move |off| home.offset(*off))
    }

    /// 两种方块占的格子是否一样。
    pub(crate) fn same(&self, a: BlockId, b: BlockId) -> bool {
        self.kinds.get(&a) == self.kinds.get(&b)
    }
}

impl BlockEntities {
    /// `pos` 所属机器的主格：占位格给出主格，其余位置原样返回。
    pub fn home(&self, pos: BlockPos) -> BlockPos {
        self.bodies.home(pos).unwrap_or(pos)
    }
}

impl Factory {
    /// 照方块表登记多格机器：各朝向算同一台机器，任意一格都通到主格。
    /// 在各内容装好机器种类之后调用。
    pub fn register_bodies(&mut self, blocks: &dyn BlockRegistry) {
        for i in 0..blocks.len() as u32 {
            let id = BlockId(i);
            let Some(Body::Home(cells)) = blocks.body(id) else {
                continue;
            };
            if let Some(first) = blocks.state(id).map(|s| s.first).filter(|f| *f != id) {
                self.alias_block(first, id);
            }
            self.machines.bodies.kinds.insert(id, cells.clone());
        }
    }
}
