//! 连成一片的同类方块：信息屏墙、冷却塔汽口都按片算。

use mw_world::{chunk_slab, BlockPos, ChunkPos};
use std::collections::BTreeSet;

const SIDES: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 一种方块的全部位置，按面相连分好片。
#[derive(Default)]
pub(crate) struct Patches {
    cells: BTreeSet<BlockPos>,
    groups: Vec<Vec<BlockPos>>,
    stale: bool,
}

impl Patches {
    /// 这一格现在是不是这种方块。
    pub(crate) fn observe(&mut self, pos: BlockPos, is: bool) {
        self.stale |= if is {
            self.cells.insert(pos)
        } else {
            self.cells.remove(&pos)
        };
    }

    /// 这个区块里有没有记着的格子。
    pub(crate) fn any_in(&self, chunk: ChunkPos) -> bool {
        let mut near = self.cells.range(chunk_slab(chunk));
        near.any(|p| p.chunk() == chunk)
    }

    /// 有增减就重新分片，返回分没分。
    pub(crate) fn regroup(&mut self) -> bool {
        if !std::mem::take(&mut self.stale) {
            return false;
        }
        let mut left = self.cells.clone();
        self.groups.clear();
        while let Some(first) = left.pop_first() {
            let (mut group, mut next) = (vec![first], vec![first]);
            while let Some(at) = next.pop() {
                for p in SIDES.map(|d| at.offset(d)) {
                    if left.remove(&p) {
                        group.push(p);
                        next.push(p);
                    }
                }
            }
            self.groups.push(group);
        }
        true
    }

    /// 各片的格子，片内不排序。
    pub(crate) fn groups(&self) -> &[Vec<BlockPos>] {
        &self.groups
    }
}
