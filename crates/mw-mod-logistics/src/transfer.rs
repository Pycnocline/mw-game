//! 所有管线先在端点封闭的状态下走到同一时刻，再交接货物并传播可用库存和空位。
use crate::system::{ItemLinkEntry, LogisticsSystem};
use mw_logistics::belt::{Line, LineState};
use mw_logistics::store::{ItemStore, Nothing};
use mw_logistics::{ItemId, Stack};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

// 交付后可能立即装入同样数量的货物，不能用在途总量的净变化判断是否需要重试。
struct Endpoint<'a> {
    store: &'a mut dyn ItemStore,
    changed: bool,
}

impl ItemStore for Endpoint<'_> {
    fn give(&mut self, stack: Stack) -> u32 {
        let n = self.store.give(stack);
        self.changed |= n != 0;
        n
    }

    fn take(&mut self, max: u32, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        let stack = self.store.take(max, filter);
        self.changed |= stack.is_some();
        stack
    }
}

impl ItemLinkEntry {
    // 未到期的线路可延迟对时。保存时仍写出逐线对时后的时钟和段内进度，
    // 保持旧存档及摘要逐字节相同。单独的流体推进不会改变这份时钟。
    pub(super) fn capture_at(&self, settled_ms: Option<u64>) -> LineState {
        let line = &self.link.line;
        match settled_ms {
            Some(now) if now > line.now_ms() => {
                let mut aligned = line.clone();
                Self::align(&mut aligned, now);
                aligned.capture()
            }
            _ => line.capture(),
        }
    }

    fn align(line: &mut Line, now: u64) {
        let dt = now.saturating_sub(line.now_ms());
        if dt == 0 {
            return;
        }
        // 停用数月后可能仍有在途货物。封闭端点下，最多 1024 段各耗 1000 ms
        // 后所有货物必已停稳。限制步长，避免段内耗时加上整个等待期时溢出。
        let step = dt.min(u64::from(u32::MAX / 2));
        line.advance(step, &mut Nothing, &mut Nothing);
        if step < dt {
            debug_assert!(line.next_event_ms().is_none());
            let mut state = line.capture();
            state.now_ms = now;
            line.restore(state).expect("本线状态");
        }
    }

    fn hand_off(&mut self) -> (bool, bool) {
        // 本模块登记的箱间线都是无泵管段，只有管线本身会向箱子取货。
        debug_assert!(self.link.pump.is_none());
        let mut src = self.link.src.write().unwrap_or_else(|e| e.into_inner());
        let mut dst = self.link.dst.write().unwrap_or_else(|e| e.into_inner());
        let mut from = Endpoint {
            store: &mut *src,
            changed: false,
        };
        let mut to = Endpoint {
            store: &mut *dst,
            changed: false,
        };
        self.link.line.advance(0, &mut from, &mut to);
        (from.changed, to.changed)
    }
}

fn renumber(i: usize, removed: usize) -> usize {
    i - usize::from(i > removed)
}

/// 从编号集合里去掉一条线，其后的编号各减一。
pub(super) fn cut(ids: &mut BTreeSet<usize>, removed: usize) {
    ids.remove(&removed);
    if ids.last().is_some_and(|&i| i > removed) {
        let old = std::mem::take(ids).into_iter();
        *ids = old.map(|i| renumber(i, removed)).collect();
    }
}

// 只索引已登记的线，编号就是登记序。读档时重建，不进入存档。
#[derive(Default)]
pub(super) struct Schedule {
    incoming: BTreeMap<BlockPos, Vec<usize>>,
    outgoing: BTreeMap<BlockPos, Vec<usize>>,
    deadlines: BTreeSet<(u64, usize)>,
    pending: BTreeSet<usize>,
    retry: VecDeque<usize>,
    waiting: Vec<bool>,
    pub(super) settled_ms: Option<u64>,
    pub(super) in_transit: u64,
}

impl Schedule {
    pub(super) fn put(&mut self, src: BlockPos) {
        if let Some(ids) = self.outgoing.get(&src) {
            self.pending.extend(ids);
        }
    }

    fn register(&mut self, line: &ItemLinkEntry) {
        let id = self.waiting.len();
        self.waiting.push(false);
        self.incoming.entry(line.dst_pos).or_default().push(id);
        self.outgoing.entry(line.src_pos).or_default().push(id);
        self.pending.insert(id);
        self.in_transit += u64::from(line.link.line.in_transit());
    }

    /// 去掉一条线，其后的编号各减一。在这条线退货之前调用。
    pub(super) fn remove(&mut self, id: usize, line: &ItemLinkEntry) {
        if id >= self.waiting.len() {
            return;
        }
        debug_assert!(self.retry.is_empty(), "两次结算之间没有待重试的线");
        self.waiting.remove(id);
        self.in_transit -= u64::from(line.link.line.in_transit());
        for (ends, pos) in [
            (&mut self.incoming, line.dst_pos),
            (&mut self.outgoing, line.src_pos),
        ] {
            if let Some(ids) = ends.get_mut(&pos) {
                ids.retain(|&i| i != id);
                if ids.is_empty() {
                    ends.remove(&pos);
                }
            }
            for i in ends.values_mut().flatten() {
                *i = renumber(*i, id);
            }
        }
        let deadlines = std::mem::take(&mut self.deadlines).into_iter();
        self.deadlines = deadlines
            .filter(|&(_, i)| i != id)
            .map(|(t, i)| (t, renumber(i, id)))
            .collect();
        cut(&mut self.pending, id);
    }

    fn next(&mut self) -> Option<(usize, bool)> {
        if let Some(i) = self.pending.pop_first() {
            return Some((i, true));
        }
        let i = self.retry.pop_front()?;
        self.waiting[i] = false;
        Some((i, false))
    }
}

impl LogisticsSystem {
    pub(super) fn next_item_ms(&self) -> Option<u64> {
        if self.schedule.settled_ms.is_none() {
            // 刚读档，保留上次结算后尚未推进的线路原状。
            self.item_links
                .iter()
                .filter_map(|e| e.link.line.next_event_ms())
                .min()
        } else {
            self.schedule.deadlines.first().map(|&(t, _)| t)
        }
    }

    pub(super) fn settle_items(&mut self, now: u64) {
        let s = &mut self.schedule;
        for line in &self.item_links[s.waiting.len()..] {
            s.register(line);
        }
        // 全部线路同刻到期时，首轮就是连续的登记序。无需把每一个
        // 编号从一棵有序树搬到另一棵，也不需要邻线重复登记。
        let all_due = s.deadlines.len() == self.item_links.len()
            && s.deadlines.last().is_some_and(|&(t, _)| t <= now);
        let mut sweep = 0..0;
        if all_due {
            sweep = 0..self.item_links.len();
            s.deadlines.clear();
            s.pending.clear();
        }
        while let Some(&(t, i)) = s.deadlines.first() {
            if t > now {
                break;
            }
            s.deadlines.pop_first();
            s.pending.insert(i);
        }
        s.settled_ms = Some(now);

        // 首轮按登记顺序，未轮到的邻线仍须在原位执行。已经过号的邻线
        // 和后续重试则按腾位、入货的先后排队，与全量首轮扫描完全同序。
        while let Some((i, first)) = sweep.next().map(|i| (i, true)).or_else(|| s.next()) {
            let line = &mut self.item_links[i];
            let was_free = line.link.line.entry_free();
            if !all_due {
                if let Some(t) = line.link.line.next_event_ms() {
                    s.deadlines.remove(&(t, i));
                }
            }
            s.in_transit -= u64::from(line.link.line.in_transit());
            ItemLinkEntry::align(&mut line.link.line, now);
            let (freed, delivered) = line.hand_off();
            s.in_transit += u64::from(line.link.line.in_transit());
            if !all_due {
                if let Some(t) = line.link.line.next_event_ms() {
                    s.deadlines.insert((t, i));
                }
            }
            // 线路建立后，快照里只有首段可用量随结算而变化。
            if was_free != line.link.line.entry_free() {
                self.changes.lines.insert(i);
            }
            let mut retry = |ids: Option<&Vec<usize>>| {
                for &id in ids.into_iter().flatten() {
                    if first && id > i {
                        if !all_due {
                            s.pending.insert(id);
                        }
                    } else if !s.waiting[id] {
                        s.retry.push_back(id);
                        s.waiting[id] = true;
                    }
                }
            };
            if freed {
                self.changes.chests.insert(line.src_pos);
                retry(s.incoming.get(&line.src_pos));
            }
            if delivered {
                self.changes.chests.insert(line.dst_pos);
                retry(s.outgoing.get(&line.dst_pos));
            }
        }
        if all_due {
            s.deadlines = self
                .item_links
                .iter()
                .enumerate()
                .filter_map(|(i, line)| line.link.line.next_event_ms().map(|t| (t, i)))
                .collect();
        }
    }
}

#[cfg(test)]
mod tests;
