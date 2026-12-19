//! 站点底层存储：默认平面表，启用分区后按区域分桶并缓存每桶最早到期时间。

use super::{Entry, Site};
use crate::{BlockPos, RegionGrid, RegionId, Wake, Writer};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};
use std::sync::Arc;

type FlatCells<S> = BTreeMap<BlockPos, Entry<S>>;

/// 单个区域内的站点表、局部到期队列与最早到期缓存。
pub(super) struct Bucket<S> {
    pub(super) cells: FlatCells<S>,
    pub(super) queue: BTreeSet<(u64, BlockPos)>,
    pub(super) min_due: Option<u64>,
}

impl<S> Bucket<S> {
    pub(super) fn new() -> Self {
        Self {
            cells: BTreeMap::new(),
            queue: BTreeSet::new(),
            min_due: None,
        }
    }
    pub(super) fn sync_min_due(&mut self) {
        self.min_due = self.queue.first().map(|&(t, _)| t);
    }
    fn due_count_up_to(&self, now: u64, limit: usize) -> usize {
        self.queue
            .iter()
            .take_while(|&&(t, _)| t <= now)
            .take(limit)
            .count()
    }
}

/// 按区域分桶的站点集合。
pub(super) struct Bucketed<S> {
    pub(super) grid: RegionGrid,
    pub(super) min_due: usize,
    pub(super) buckets: BTreeMap<RegionId, Bucket<S>>,
    pub(super) next_due: BTreeSet<(u64, RegionId)>,
}

impl<S: Site> Bucketed<S> {
    fn new(grid: RegionGrid, min_due: usize) -> Self {
        Self {
            grid,
            min_due,
            buckets: BTreeMap::new(),
            next_due: BTreeSet::new(),
        }
    }
    pub(super) fn wake(&self) -> Wake {
        self.next_due
            .first()
            .map_or(Wake::Idle, |&(t, _)| Wake::At(t))
    }
    pub(super) fn pop_due_regions(&mut self, now: u64) -> Vec<RegionId> {
        let mut out = Vec::new();
        while let Some(&(t, rid)) = self.next_due.first() {
            if t > now {
                break;
            }
            self.next_due.pop_first();
            out.push(rid);
        }
        out
    }
    /// 只需判断到期站点数是否达到 `min_due`，达到即提前返回，不做全量计数。
    pub(super) fn has_min_due(&self, due_rids: &[RegionId], now: u64) -> bool {
        if due_rids.len() >= self.min_due {
            return true;
        }
        let mut total = 0usize;
        for &rid in due_rids {
            total += self.buckets[&rid].due_count_up_to(now, self.min_due - total);
            if total >= self.min_due {
                return true;
            }
        }
        false
    }
    fn save(&self) -> Vec<u8> {
        let mut w = Writer::new();
        let n: usize = self.buckets.values().map(|b| b.cells.len()).sum();
        w.u32(n as u32);
        let mut iters: Vec<_> = self
            .buckets
            .values()
            .map(|b| b.cells.iter().peekable())
            .collect();
        let mut heap = BinaryHeap::with_capacity(iters.len());
        for (idx, it) in iters.iter_mut().enumerate() {
            if let Some(&(&pos, _)) = it.peek() {
                heap.push(Reverse((pos, idx)));
            }
        }
        while let Some(Reverse((_, idx))) = heap.pop() {
            if let Some((&p, row)) = iters[idx].next() {
                w.i32(p.x)
                    .i32(p.y)
                    .i32(p.z)
                    .u64(row.at)
                    .bytes(&row.state.encode());
                if let Some(&(&next, _)) = iters[idx].peek() {
                    heap.push(Reverse((next, idx)));
                }
            }
        }
        w.finish()
    }
}

fn insert_flat<S: Site>(
    cells: &mut FlatCells<S>,
    queue: &mut BTreeSet<(u64, BlockPos)>,
    pos: BlockPos,
    mut row: Entry<S>,
) -> Arc<S::View> {
    if let Some(at) = cells.get(&pos).and_then(|e| e.due) {
        queue.remove(&(at, pos));
    }
    row.schedule(row.at);
    if let Some(at) = row.due {
        queue.insert((at, pos));
    }
    let view = Arc::new(row.state.view());
    cells.insert(pos, row);
    view
}

fn remove_flat<S>(cells: &mut FlatCells<S>, queue: &mut BTreeSet<(u64, BlockPos)>, pos: BlockPos) {
    if let Some(row) = cells.remove(&pos) {
        if let Some(at) = row.due {
            queue.remove(&(at, pos));
        }
    }
}

/// 站点内部存储布局。未启用分区时保持平面结构，避免轻量站点承担额外分桶开销。
pub(super) enum Storage<S: Site> {
    Flat {
        cells: FlatCells<S>,
        queue: BTreeSet<(u64, BlockPos)>,
    },
    Bucketed(Bucketed<S>),
}

impl<S: Site> Storage<S> {
    pub(super) fn flat() -> Self {
        Self::Flat {
            cells: BTreeMap::new(),
            queue: BTreeSet::new(),
        }
    }
    pub(super) fn empty_like(&self) -> Self {
        match self {
            Self::Flat { .. } => Self::flat(),
            Self::Bucketed(b) => Self::Bucketed(Bucketed::new(b.grid, b.min_due)),
        }
    }
    pub(super) fn wake(&self) -> Wake {
        match self {
            Self::Flat { queue, .. } => queue.first().map_or(Wake::Idle, |&(t, _)| Wake::At(t)),
            Self::Bucketed(b) => b.wake(),
        }
    }
    pub(super) fn contains_key(&self, pos: &BlockPos) -> bool {
        self.get(pos).is_some()
    }
    pub(super) fn get(&self, pos: &BlockPos) -> Option<&Entry<S>> {
        match self {
            Self::Flat { cells, .. } => cells.get(pos),
            Self::Bucketed(b) => b.buckets.get(&b.grid.of_block(*pos))?.cells.get(pos),
        }
    }
    pub(super) fn install(&mut self, pos: BlockPos, row: Entry<S>) -> Arc<S::View> {
        match self {
            Self::Flat { cells, queue } => insert_flat(cells, queue, pos, row),
            Self::Bucketed(b) => {
                let rid = b.grid.of_block(pos);
                let bucket = b.buckets.entry(rid).or_insert_with(Bucket::new);
                if let Some(old) = bucket.min_due {
                    b.next_due.remove(&(old, rid));
                }
                let view = insert_flat(&mut bucket.cells, &mut bucket.queue, pos, row);
                bucket.sync_min_due();
                if let Some(new) = bucket.min_due {
                    b.next_due.insert((new, rid));
                }
                view
            }
        }
    }
    pub(super) fn uninstall(&mut self, pos: BlockPos) {
        match self {
            Self::Flat { cells, queue } => remove_flat(cells, queue, pos),
            Self::Bucketed(b) => {
                let rid = b.grid.of_block(pos);
                let Some(bucket) = b.buckets.get_mut(&rid) else {
                    return;
                };
                if let Some(old) = bucket.min_due {
                    b.next_due.remove(&(old, rid));
                }
                remove_flat(&mut bucket.cells, &mut bucket.queue, pos);
                bucket.sync_min_due();
                if bucket.cells.is_empty() {
                    b.buckets.remove(&rid);
                } else if let Some(new) = bucket.min_due {
                    b.next_due.insert((new, rid));
                }
            }
        }
    }
    pub(super) fn save(&self) -> Vec<u8> {
        match self {
            Self::Flat { cells, .. } => {
                let mut w = Writer::new();
                w.u32(cells.len() as u32);
                for (&p, row) in cells {
                    w.i32(p.x)
                        .i32(p.y)
                        .i32(p.z)
                        .u64(row.at)
                        .bytes(&row.state.encode());
                }
                w.finish()
            }
            Self::Bucketed(b) => b.save(),
        }
    }
    pub(super) fn into_flat(self) -> Self {
        match self {
            Self::Bucketed(b) => {
                let (mut cells, mut queue) = (BTreeMap::new(), BTreeSet::new());
                for bucket in b.buckets.into_values() {
                    cells.extend(bucket.cells);
                    queue.extend(bucket.queue);
                }
                Self::Flat { cells, queue }
            }
            flat => flat,
        }
    }
    pub(super) fn into_bucketed(self, grid: RegionGrid, min_due: usize) -> Self {
        let mut out = Bucketed::new(grid, min_due);
        let push = |out: &mut Bucketed<S>, cells: FlatCells<S>| {
            for (pos, row) in cells {
                let b = out
                    .buckets
                    .entry(grid.of_block(pos))
                    .or_insert_with(Bucket::new);
                if let Some(at) = row.due {
                    b.queue.insert((at, pos));
                }
                b.cells.insert(pos, row);
            }
        };
        match self {
            Self::Flat { cells, .. } => push(&mut out, cells),
            Self::Bucketed(b) => b
                .buckets
                .into_values()
                .for_each(|bk| push(&mut out, bk.cells)),
        }
        for (&rid, b) in &mut out.buckets {
            b.sync_min_due();
            if let Some(md) = b.min_due {
                out.next_due.insert((md, rid));
            }
        }
        Self::Bucketed(out)
    }
}
