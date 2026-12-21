//! 有局部瓶颈的支路不能用全网单一截止位置恢复授权。
use super::{Page, Wait};
use mw_power::LoadResult;

impl Page {
    pub(in crate::plant::resident) fn powered_prefix(&self, count: usize) -> bool {
        self.rows.iter().take(count).all(|row| row.on)
    }

    // 上次整页获电。先统计本时刻释放的槽和下一期限，用计数参与全局裁决。
    // 暂时保留在制位，只有本轮失去整页授权才需要逐行恢复待开工队列。
    pub(super) fn prepare_powered(&mut self, continuous: bool) {
        let mut due = 0;
        self.next = u64::MAX;
        if continuous {
            self.settle(true);
            self.next = self.rows.iter().map(|r| r.left).min().unwrap();
        } else {
            // 限电下只走到首个完工点。此时所有行上次均在制且获电。
            let dt = std::mem::take(&mut self.pending);
            debug_assert!(dt > 0);
            for row in &mut self.rows {
                debug_assert!(row.on && row.running && dt <= row.left);
                row.served += dt;
                row.left -= dt;
                if row.left == 0 {
                    due += 1;
                    row.left = row.duration;
                }
                self.next = self.next.min(row.left);
            }
        }
        self.counts = [self.rows.len() - due, due];
    }

    fn apply(&mut self, report: bool) {
        if report && self.dirty && self.previous == [self.rows.len(), 0] {
            if self.grant == self.counts {
                self.changed = self.counts[1] != 0;
                return;
            }
            if self.counts[1] != 0 {
                // 至少走过一毫秒且未越过首个完工点，只有刚完工的行剩余整周期。
                for row in &mut self.rows {
                    row.running = row.left != row.duration;
                }
            }
        }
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
        let stock = &self.stock[offset];
        if (receive && stock.items.0 == item) || (!receive && stock.items.1 == item) {
            let counters = self
                .cargo
                .0
                .get_or_insert_with(|| std::sync::Arc::new(vec![[0; 2]; self.rows.len()]));
            std::sync::Arc::make_mut(counters)[offset][usize::from(!receive)] += u64::from(n);
        }
        self.mark_changed();
    }

    pub(in crate::plant::resident) fn phase(&self) -> Option<(u64, u64, bool)> {
        let phase = |c: &super::Clock| (c.left, c.duration, c.running);
        let first = phase(self.rows.first()?);
        self.rows.iter().all(|c| phase(c) == first).then_some(first)
    }
}
