//! 待网格化区块的二叉堆队列：记录建堆中心，跨区块时重建，配合集合去重。

use mw_world::ChunkPos;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};

/// 维护待网格化区块集合及其按距 `heap_center` 升序排列的最小堆。
pub(super) struct MeshQueue {
    set: HashSet<ChunkPos>,
    heap: BinaryHeap<Reverse<(i64, ChunkPos)>>,
    heap_center: ChunkPos,
    /// 看过、暂时还不能建的区块。仍算在队里，[`Self::recall`] 之前不再弹出。
    parked: Vec<ChunkPos>,
}

impl MeshQueue {
    pub(super) fn new(center: ChunkPos) -> Self {
        Self {
            set: HashSet::new(),
            heap: BinaryHeap::new(),
            heap_center: center,
            parked: Vec::new(),
        }
    }

    pub(super) fn len(&self) -> usize {
        self.set.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.set.is_empty()
    }

    pub(super) fn contains(&self, pos: &ChunkPos) -> bool {
        self.set.contains(pos)
    }

    /// 跨区块时按新中心重建堆，并顺带清掉懒删除的旧项。
    pub(super) fn ensure_center(&mut self, center: ChunkPos) {
        if center == self.heap_center {
            return;
        }
        self.heap_center = center;
        self.heap.clear();
        self.parked.clear();
        self.heap.reserve(self.set.len());
        for &pos in &self.set {
            self.heap.push(Reverse((pos.dist_sq(center), pos)));
        }
    }

    pub(super) fn insert(&mut self, pos: ChunkPos) {
        if self.set.insert(pos) {
            self.heap
                .push(Reverse((pos.dist_sq(self.heap_center), pos)));
        }
    }

    pub(super) fn extend(&mut self, iter: impl IntoIterator<Item = ChunkPos>) {
        for pos in iter {
            self.insert(pos);
        }
    }

    /// 把刚弹出、还不能建的区块放回队里，但先不再弹出，下一帧接着往远处看。
    pub(super) fn park(&mut self, pos: ChunkPos) {
        if self.set.insert(pos) {
            self.parked.push(pos);
        }
    }

    /// 搁置的重新参加排队，从最近处看起。
    pub(super) fn recall(&mut self) {
        for pos in std::mem::take(&mut self.parked) {
            if self.set.contains(&pos) {
                self.heap
                    .push(Reverse((pos.dist_sq(self.heap_center), pos)));
            }
        }
    }

    /// O(1) 懒删除；下次 `pop` 或重建堆时丢弃失效项。
    pub(super) fn remove(&mut self, pos: &ChunkPos) {
        self.set.remove(pos);
    }

    /// 弹出距 `heap_center` 最近的待网格化区块。
    pub(super) fn pop(&mut self) -> Option<ChunkPos> {
        while let Some(Reverse((_, pos))) = self.heap.pop() {
            if self.set.remove(&pos) {
                return Some(pos);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rebuilds_heap_and_pops_nearest_after_center_move() {
        let mut q = MeshQueue::new(ChunkPos::new(0, 0, 0));
        let near_old = ChunkPos::new(1, 0, 0);
        let mid = ChunkPos::new(5, 0, 0);
        let near_new = ChunkPos::new(10, 0, 0);
        q.extend([near_old, mid, near_new]);
        q.remove(&mid);
        // 移至 (9, 0, 0) 后，堆必须按新中心重建且丢弃懒删除的 mid。
        q.ensure_center(ChunkPos::new(9, 0, 0));
        assert_eq!(q.len(), 2);
        assert_eq!(q.pop(), Some(near_new));
        assert_eq!(q.pop(), Some(near_old));
        assert_eq!(q.pop(), None);
    }

    #[test]
    fn parked_chunks_stay_queued_and_come_back_nearest_first() {
        let at = |x| ChunkPos::new(x, 0, 0);
        let mut q = MeshQueue::new(at(0));
        q.extend([at(1), at(2), at(3)]);
        let first = q.pop().unwrap();
        q.park(first);
        assert!(q.contains(&at(1)) && q.len() == 3);
        q.insert(at(1)); // 又脏了一次，不会多出一份。
        assert_eq!(q.pop(), Some(at(2)), "接着看远一点的");
        q.recall();
        assert_eq!(
            [q.pop(), q.pop(), q.pop()],
            [Some(at(1)), Some(at(3)), None]
        );
        // 搁置期间撤掉的不再回来；换了中心时搁置的也重新排。
        q.extend([at(4), at(5)]);
        q.pop().into_iter().for_each(|p| q.park(p));
        q.remove(&at(4));
        q.recall();
        assert_eq!(q.pop(), Some(at(5)));
        q.park(at(5));
        q.ensure_center(at(9));
        assert_eq!([q.pop(), q.pop()], [Some(at(5)), None]);
    }
}
