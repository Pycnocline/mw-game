//! 有局部瓶颈的支路不能用全网单一截止位置恢复授权。
use super::{Page, Wait};
use mw_power::LoadResult;

impl Page {
    fn apply(&mut self, report: bool) {
        if !self.dirty {
            if self.grant == self.previous {
                return;
            }
            // 未到完工点，只须在改变供电位前结算旧授权。
            self.settle(false);
        }
        self.changed = false;
        self.next = u64::MAX;
        if self.grant[0] + self.grant[1] != self.rows.len() {
            self.periods = None;
        }
        let mut left = self.grant;
        let mut switched = false;
        for (i, row) in self.rows.iter_mut().enumerate() {
            let n = &mut left[usize::from(!row.running)];
            if row.on != (*n != 0) {
                switched = true;
                if report {
                    let node = self.requests[i].port.node;
                    let delta = if row.on { -1 } else { 1 };
                    if let Some(last) = self.transfers.last_mut().filter(|s| s.0 == node) {
                        last.1 += delta;
                    } else {
                        self.transfers.push((node, delta));
                    }
                }
            }
            row.on = *n != 0;
            if row.on {
                *n -= 1;
                self.changed |= !row.running;
                row.running = true;
                self.next = self.next.min(row.left);
            }
        }
        if switched {
            self.mark_changed();
        }
    }

    pub(in crate::plant::resident) fn prefix(&mut self, report: bool) {
        if !self.waits.is_empty() {
            self.waits.clear();
            self.previous = [usize::MAX; 2];
        }
        self.apply(report);
    }

    pub(in crate::plant::resident) fn individual(&mut self, loads: &[LoadResult]) {
        self.periods = None;
        self.settle(false);
        self.changed = false;
        self.next = u64::MAX;
        self.waits.resize(self.rows.len(), Wait::None);
        let mut pos = self.grant;
        let mut changed = false;
        for (row, wait) in self.rows.iter_mut().zip(&mut self.waits) {
            let i = &mut pos[usize::from(!row.running)];
            let grant = &loads[*i];
            *i += 1;
            *wait = grant.wait;
            let on = grant.granted != 0;
            changed |= row.on != on;
            row.on = on;
            if on {
                self.changed |= !row.running;
                row.running = true;
                self.next = self.next.min(row.left);
            }
        }
        if changed {
            self.mark_changed();
        }
    }

    // 只能提取成品、增加进料，原窗口内的库存和输出空间证明仍保守成立。
    pub(in crate::plant) fn transferred(
        &mut self,
        offset: usize,
        item: u32,
        n: u32,
        receive: bool,
    ) {
        self.periods = None;
        let stock = &mut self.stock[offset];
        if receive && stock.items.0 == item {
            stock.received += u64::from(n);
        } else if !receive && stock.items.1 == item {
            stock.shipped += u64::from(n);
        }
        self.mark_changed();
    }

    pub(in crate::plant::resident) fn phase(&self) -> Option<(u64, u64, bool)> {
        let phase = |c: &super::Clock| (c.left, c.duration, c.running);
        let first = phase(self.rows.first()?);
        self.rows.iter().all(|c| phase(c) == first).then_some(first)
    }
}
