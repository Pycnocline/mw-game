//! 连接臂的逐格断面：记下哪些格子的哪些面不接线。
//!
//! 只影响 [`crate::parts::connection_mask`]，进而影响网格、点选和碰撞。世界本身不存盘这张表，
//! 由使用它的系统保存并在读档后写回；方块换掉时自动清除。按区块分组，快照只复制指针。

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::coords::BlockPos;
use crate::world::World;

/// 一个区块里的断面：键是区块内下标，值的第 i 位表示 `Face::ALL[i]` 面断开。
pub type ChunkCuts = Arc<BTreeMap<u16, u8>>;

pub(crate) fn lookup(cuts: Option<&ChunkCuts>, pos: BlockPos) -> u8 {
    cuts.and_then(|c| c.get(&(pos.local().index() as u16)).copied())
        .unwrap_or(0)
}

impl World {
    /// 设置一格的断面掩码，0 表示全部接通。有变化时标记网格重建。
    pub fn set_cut(&mut self, pos: BlockPos, mask: u8) {
        if lookup(self.cuts.get(&pos.chunk()), pos) == mask {
            return;
        }
        let chunk = self.cuts.entry(pos.chunk()).or_default();
        let index = pos.local().index() as u16;
        if mask == 0 {
            Arc::make_mut(chunk).remove(&index);
        } else {
            Arc::make_mut(chunk).insert(index, mask);
        }
        if chunk.is_empty() {
            self.cuts.remove(&pos.chunk());
        }
        self.mark_dirty_around(pos);
    }
}
