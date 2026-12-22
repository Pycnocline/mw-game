//! 地形变化的流水：每个地形写入口都经过 [`super::TerrainSystem`]，所以只在这里记一次就不会漏。
//! 读者各记自己读到第几条，按顺序补读；落后太多时由读者改为重看全部区块。

use mw_world::{BlockId, BlockPos, ChunkPos};
use std::collections::VecDeque;

/// 最多留多少条。一刻里的改动再多，读者也只是退回到重看区块。
const KEEP: usize = 65_536;

/// 一次地形变化。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerrainEvent {
    /// 一格换了方块。
    Edited {
        /// 位置。
        at: BlockPos,
        /// 原来的方块。
        old: BlockId,
        /// 现在的方块。
        new: BlockId,
    },
    /// 区块装入。
    Mounted(ChunkPos),
    /// 区块移出。
    Dropped(ChunkPos),
}

/// 最近的地形变化，编号从 0 起连续递增。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerrainLog {
    first: u64,
    events: VecDeque<TerrainEvent>,
}

impl TerrainLog {
    /// 下一条的编号。
    pub fn end(&self) -> u64 {
        self.first + self.events.len() as u64
    }

    /// 从第 `seq` 条起的全部变化；已经不全时返回 `None`。
    pub fn since(&self, seq: u64) -> Option<impl Iterator<Item = TerrainEvent> + '_> {
        let skip = seq.checked_sub(self.first)?;
        (seq <= self.end()).then(|| self.events.range(skip as usize..).copied())
    }

    pub(super) fn append(&mut self, new: &mut Vec<TerrainEvent>) {
        self.events.extend(new.drain(..));
        let extra = self.events.len().saturating_sub(KEEP);
        self.events.drain(..extra);
        self.first += extra as u64;
    }
}
