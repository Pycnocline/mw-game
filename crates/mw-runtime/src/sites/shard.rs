//! 按区域分桶原地并行结算到期站点，结果与串行一致。

use super::bucket::{Bucket, Bucketed};
use super::{Site, SiteChanged, SiteViews};
use crate::{BlockPos, Context, RegionId};
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};
use std::sync::Arc;

type Done<V> = (u64, BlockPos, Arc<V>);
type WorkItem<'a, S> = (RegionId, &'a mut Bucket<S>, Vec<Done<<S as Site>::View>>);

pub(super) fn tick_bucketed<S: Site>(
    ctx: &mut Context<'_>,
    b: &mut Bucketed<S>,
    views: &mut SiteViews<S::View>,
    seed: u64,
    resumed: bool,
    now: u64,
) {
    let mut due_rids = b.pop_due_regions(now);
    if due_rids.is_empty() {
        return;
    }
    if !b.has_min_due(&due_rids, now) {
        tick_bucketed_serial(ctx, b, views, &due_rids, seed, resumed, now);
        return;
    }
    let mut work: Vec<WorkItem<'_, S>> = Vec::with_capacity(due_rids.len());
    if due_rids.len() == b.buckets.len() {
        for (&rid, bucket) in &mut b.buckets {
            work.push((rid, bucket, Vec::new()));
        }
    } else {
        due_rids.sort_unstable();
        let mut iter = due_rids.into_iter().peekable();
        for (&rid, bucket) in &mut b.buckets {
            if iter.peek() == Some(&rid) {
                iter.next();
                work.push((rid, bucket, Vec::new()));
                if iter.peek().is_none() {
                    break;
                }
            }
        }
    }
    ctx.par().each(&mut work, |(_, bucket, done)| {
        while let Some(&(due, p)) = bucket.queue.first() {
            if due > now {
                break;
            }
            bucket.queue.pop_first();
            // 恢复后逾期的预约只按当前时刻结算一次，不逐个补跑历史周期。
            let t = if resumed && due < now { now } else { due };
            let row = bucket.cells.get_mut(&p).expect("队列只包含已安装的站点");
            if row.state.advance(row.at, t, seed) {
                done.push((t, p, Arc::new(row.state.view())));
            }
            row.schedule(t);
            if let Some(next) = row.due {
                bucket.queue.insert((next, p));
            }
        }
        bucket.sync_min_due();
        // 恢复时逾期项会被钳制到 now，可能打乱局内升序，局部补排序以保持归并前提。
        if resumed {
            done.sort_by_key(|(t, p, _)| (*t, *p));
        }
    });
    let mut done_lists = Vec::with_capacity(work.len());
    for (rid, bucket, done) in work {
        if let Some(md) = bucket.min_due {
            b.next_due.insert((md, rid));
        }
        if !done.is_empty() {
            done_lists.push(done);
        }
    }
    merge_done::<S>(ctx, views, done_lists);
}

fn tick_bucketed_serial<S: Site>(
    ctx: &mut Context<'_>,
    b: &mut Bucketed<S>,
    views: &mut SiteViews<S::View>,
    due_rids: &[RegionId],
    seed: u64,
    resumed: bool,
    now: u64,
) {
    let mut frontier: BTreeSet<(u64, BlockPos, RegionId)> = BTreeSet::new();
    for &rid in due_rids {
        if let Some(&(due, p)) = b.buckets[&rid].queue.first() {
            if due <= now {
                frontier.insert((due, p, rid));
            }
        }
    }
    while let Some((due, p, rid)) = frontier.pop_first() {
        let t = if resumed && due < now { now } else { due };
        let bucket = b.buckets.get_mut(&rid).expect("到期区域必须存在");
        bucket.queue.pop_first();
        let row = bucket.cells.get_mut(&p).expect("队列只包含已安装的站点");
        if row.state.advance(row.at, t, seed) {
            ctx.changed();
            apply_done::<S>(ctx, views, t, p, Arc::new(row.state.view()));
        }
        row.schedule(t);
        if let Some(next) = row.due {
            bucket.queue.insert((next, p));
        }
        bucket.sync_min_due();
        if let Some(&(nd, np)) = bucket.queue.first() {
            if nd <= now {
                frontier.insert((nd, np, rid));
            }
        }
    }
    for &rid in due_rids {
        if let Some(md) = b.buckets[&rid].min_due {
            b.next_due.insert((md, rid));
        }
    }
}

fn merge_done<S: Site>(
    ctx: &mut Context<'_>,
    views: &mut SiteViews<S::View>,
    lists: Vec<Vec<Done<S::View>>>,
) {
    let mut iters: Vec<_> = lists.into_iter().map(Vec::into_iter).collect();
    if iters.is_empty() {
        return;
    }
    ctx.changed();
    if iters.len() == 1 {
        for (at_ms, pos, view) in iters.pop().expect("len == 1") {
            apply_done::<S>(ctx, views, at_ms, pos, view);
        }
        return;
    }
    let mut heads: Vec<Option<Done<S::View>>> = Vec::with_capacity(iters.len());
    let mut heap: BinaryHeap<Reverse<(u64, BlockPos, usize)>> =
        BinaryHeap::with_capacity(iters.len());
    for (idx, it) in iters.iter_mut().enumerate() {
        if let Some(item) = it.next() {
            heap.push(Reverse((item.0, item.1, idx)));
            heads.push(Some(item));
        } else {
            heads.push(None);
        }
    }
    while let Some(Reverse((_, _, idx))) = heap.pop() {
        let (at_ms, pos, view) = heads[idx].take().expect("堆项对应有效队首");
        if let Some(next) = iters[idx].next() {
            heap.push(Reverse((next.0, next.1, idx)));
            heads[idx] = Some(next);
        }
        apply_done::<S>(ctx, views, at_ms, pos, view);
    }
}

fn apply_done<S: Site>(
    ctx: &mut Context<'_>,
    views: &mut SiteViews<S::View>,
    at_ms: u64,
    pos: BlockPos,
    view: Arc<S::View>,
) {
    if let Some(slot) = views.get_mut(&pos) {
        *slot = view;
    } else {
        views.insert(pos, view);
    }
    ctx.emit(SiteChanged {
        system: S::ID,
        pos,
        at_ms,
    });
}
