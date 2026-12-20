//! 大量独立电源只有少量出力时，事件查询和实际扣款共用同一份非零出力表。
//! 表中只缓存分配结果，燃料、储量和漏损每次从当前电网读取。
use super::{Allocation, Arc, Grid, Power, SourceKind};
use std::sync::Weak;

/// 对同一份不可变分配复用稀疏电源表，换表后自动重建。小网和密集输出仍走连续扫描。
#[derive(Default)]
pub struct SourceIndex {
    last: Weak<Allocation>,
    outputs: Vec<(usize, Power)>,
}

impl SourceIndex {
    fn sparse(&mut self, alloc: &Arc<Allocation>) -> bool {
        let n = alloc.source_out.len();
        if n < 1024 {
            return false;
        }
        let key = Arc::downgrade(alloc);
        if !self.last.ptr_eq(&key) {
            self.last = key;
            self.outputs.clear();
            self.outputs.extend(
                alloc
                    .source_out
                    .iter()
                    .copied()
                    .enumerate()
                    .filter(|&(_, w)| w != 0)
                    .take(n / 4 + 1),
            );
        }
        self.outputs.len() <= n / 4
    }

    /// 与 Grid::next_event_ms 相同，包含所有储能变化。
    pub fn next_event_ms(&mut self, grid: &Grid, alloc: &Arc<Allocation>) -> Option<u64> {
        if self.sparse(alloc) {
            grid.next_for(alloc, self.outputs.iter().copied())
        } else {
            grid.next_event_ms(alloc)
        }
    }

    /// 与 Grid::advance 相同，上层须按最近事件限制时长。
    pub fn advance(&mut self, grid: &mut Grid, alloc: &Arc<Allocation>, dt_ms: u64) {
        if self.sparse(alloc) {
            grid.advance_for(alloc, dt_ms, self.outputs.iter().copied())
        } else {
            grid.advance(alloc, dt_ms)
        }
    }
}

impl Grid {
    /// Milliseconds until a fuel tank or store changes regime under this allocation.
    pub fn next_event_ms(&self, alloc: &Allocation) -> Option<u64> {
        self.next_for(alloc, alloc.source_out.iter().copied().enumerate())
    }

    fn next_for(
        &self,
        alloc: &Allocation,
        active: impl Iterator<Item = (usize, Power)>,
    ) -> Option<u64> {
        let mut best: Option<u64> = None;
        let mut note = |dt: u64| best = Some(best.map_or(dt, |b| b.min(dt)).max(1));
        for (i, out) in active {
            if out > 0 && self.spec.sources[i].kind == SourceKind::Fuel {
                note(self.fuel[i] / out);
            }
        }
        for (i, store) in self.spec.stores.iter().enumerate() {
            let held = self.stored[i];
            let drain = alloc.store_out[i] + if held > 0 { store.leak } else { 0 };
            let fill = alloc.store_in[i];
            if drain > fill && held > 0 {
                note(held / (drain - fill));
            } else if fill > drain {
                note((store.capacity - held) / (fill - drain));
            }
        }
        best
    }

    /// Apply the allocation for `dt_ms`. Callers cap `dt_ms` by [`Grid::next_event_ms`].
    pub fn advance(&mut self, alloc: &Allocation, dt_ms: u64) {
        self.advance_for(alloc, dt_ms, alloc.source_out.iter().copied().enumerate())
    }

    fn advance_for(
        &mut self,
        alloc: &Allocation,
        dt_ms: u64,
        active: impl Iterator<Item = (usize, Power)>,
    ) {
        let mut changed = false;
        for (i, out) in active {
            if out != 0 && self.spec.sources[i].kind == SourceKind::Fuel {
                let before = self.fuel[i];
                self.fuel[i] = before.saturating_sub(out * dt_ms);
                changed |= before != self.fuel[i] && self.fuel[i] < self.spec.sources[i].max_output;
            }
        }
        for (i, store) in self.spec.stores.iter().enumerate() {
            let gain = alloc.store_in[i] * dt_ms;
            let loss = (alloc.store_out[i] + store.leak) * dt_ms;
            let before = self.stored[i];
            self.stored[i] = (before + gain).saturating_sub(loss).min(store.capacity);
            changed |= self.stored[i] != before;
        }
        if changed {
            Arc::make_mut(&mut self.supply);
        }
    }
}
