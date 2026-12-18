//! 所有管线先在端点封闭的状态下走到同一时刻，再交接货物并传播可用库存和空位。
use crate::system::{ItemLinkEntry, LogisticsSystem};
use mw_logistics::store::{ItemStore, Nothing};
use mw_logistics::{ItemId, Stack};
use mw_world::BlockPos;
use std::collections::{BTreeMap, VecDeque};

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
    fn align(&mut self, now: u64) {
        let line = &mut self.link.line;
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

impl LogisticsSystem {
    pub(super) fn settle_items(&mut self, now: u64) {
        if self.item_links.is_empty() {
            return;
        }
        let mut incoming = BTreeMap::<BlockPos, Vec<usize>>::new();
        let mut outgoing = BTreeMap::<BlockPos, Vec<usize>>::new();
        for (i, line) in self.item_links.iter_mut().enumerate() {
            line.align(now);
            incoming.entry(line.dst_pos).or_default().push(i);
            outgoing.entry(line.src_pos).or_default().push(i);
        }

        // 同时竞争一个箱子时保持登记顺序。新包必须经历正时长才能再次出线，
        // 所以即使有环，本时刻能入线的包和能交付的旧货物都是有限的。
        let mut queue: VecDeque<_> = (0..self.item_links.len()).collect();
        let mut waiting = vec![true; self.item_links.len()];
        while let Some(i) = queue.pop_front() {
            waiting[i] = false;
            let line = &mut self.item_links[i];
            let (freed, delivered) = line.hand_off();
            let mut retry = |ids: Option<&Vec<usize>>| {
                for &id in ids.into_iter().flatten() {
                    if !waiting[id] {
                        queue.push_back(id);
                        waiting[id] = true;
                    }
                }
            };
            if freed {
                retry(incoming.get(&line.src_pos));
            }
            if delivered {
                retry(outgoing.get(&line.dst_pos));
            }
        }
    }
}
