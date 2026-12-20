//! 设备页重复使用连续请求表与授权位。只对领到电的设备求期限、推进进度。
use super::super::{parallel::Cell, read_lock, write_lock};
use super::{wake::Rows, Policy, Recipe};
use mw_power::{Allocation, LoadReq, Wait};
use std::ops::Range;

struct Bid {
    row: usize,
    running: Range<usize>,
    starts: Range<usize>,
    left: u64,
    previous: Wait,
    wait: Wait,
    tank_output: bool,
    count: u64,
    on: Range<usize>,
}

#[derive(Default)]
pub(super) struct Page {
    pub ids: Vec<usize>,
    pub running: Vec<LoadReq>,
    pub starts: Vec<LoadReq>,
    pub running_offset: usize,
    pub start_offset: usize,
    pub overflow: bool,
    pub started: bool,
    pub sealed: bool,
    pub reuse: bool,
    pub timed: bool,
    pub commits: usize,
    pub shared: bool,
    pub check_seq: bool,
    pub next: u64,
    pub safe: u64,
    bids: Vec<Bid>,
    proposed: Vec<(usize, Recipe, u64)>,
    retry: bool,
    inspect: Rows,
    raw: Rows,
    full: Rows,
    requested: Rows,
    active: Vec<usize>,
    on: Vec<bool>,
    ordered: Vec<usize>,
}

impl Page {
    pub fn begin(&mut self, reset: bool) {
        if self.raw.count() != 0 {
            self.sealed = false;
            self.full = self.full.except(self.raw);
        }
        if reset {
            self.full = Rows::default();
            self.sealed = false;
            self.inspect = Rows::default();
            self.raw = Rows::default();
            for i in 0..self.ids.len() {
                self.inspect.set(i, true);
            }
        }
    }

    pub fn wake(&mut self, i: usize, raw: bool) {
        self.full.set(i, false);
        self.sealed = false;
        self.inspect.set(i, true);
        self.raw.set(i, raw);
    }

    pub fn open(&self) -> usize {
        if self.sealed {
            0
        } else {
            self.inspect.except(self.full).count()
        }
    }

    pub fn work(&self) -> usize {
        self.inspect.count()
    }

    pub fn orders(&mut self, cells: &[Cell], base: usize, policy: &Policy<'_>, retry: bool) {
        self.proposed.clear();
        self.retry = false;
        if self.sealed {
            return;
        }
        for i in self.inspect.except(self.full).iter() {
            let m = read_lock(&cells[base + i]);
            if m.batches.len() >= m.slots {
                self.full.set(i, true);
                continue;
            }
            let exhausted = m.remaining_batches() == 0;
            if exhausted {
                if let Some((recipe, n)) = policy(self.ids[i], &m) {
                    self.proposed.push((base + i, recipe, n));
                    continue;
                }
            }
            // 等待原料或输出空间，无在制、无共享槽。物品端面有精确写通知。
            // 上次的缺电原因还要由本轮分配清除，裸句柄和液罐则每次复查。
            if m.batches.is_empty()
                && m.last_wait == Wait::None
                && !self.raw.has(i)
                && m.tanks_in.is_empty()
                && m.tanks_out.is_empty()
                && (exhausted || m.startable().is_err())
            {
                self.inspect.set(i, false);
                self.requested.set(i, false);
            } else if retry && !exhausted && !self.requested.has(i) {
                self.retry |= m.startable().is_ok();
            }
        }
    }

    pub fn has_proposal(&self) -> bool {
        !self.proposed.is_empty()
    }

    pub fn apply_orders(&mut self, cells: &[Cell], retry: bool) -> Result<bool, &'static str> {
        for (row, recipe, n) in self.proposed.drain(..) {
            let mut m = write_lock(&cells[row]);
            m.set_order(recipe, n, 0)?;
            self.retry |= retry && m.startable().is_ok();
        }
        Ok(self.retry)
    }

    pub fn collect(&mut self, cells: &[Cell], base: usize) {
        self.reuse = self.sealed;
        if self.sealed {
            return;
        }
        // 缺电且已有固定订单的申请也可复用。开工、完工、端口或玩家修改会解除。
        self.sealed = true;
        self.shared = false;
        self.check_seq = false;
        self.bids.clear();
        self.starts.clear();
        self.running.clear();
        for i in self.inspect.iter() {
            let row = base + i;
            let m = read_lock(&cells[row]);
            if !self.full.has(i)
                && (m.remaining_batches() == 0
                    || self.raw.has(i)
                    || !m.tanks_in.is_empty()
                    || !m.tanks_out.is_empty())
            {
                self.sealed = false;
            }
            let first = self.running.len();
            for batch in m.batches.iter() {
                self.running.push(m.load(0, batch.mode, batch.min_tier));
            }
            let start = self.starts.len();
            if let Ok(n) = m.startable() {
                self.shared |= !m.tanks_in.is_empty() || !m.tanks_out.is_empty();
                let (mode, tier) = m.candidate().expect("startable order");
                self.starts
                    .extend(std::iter::repeat_n(m.load(0, mode, tier), n as usize));
            }
            self.check_seq |= (self.starts.len() - start) as u64 > u64::MAX - m.next_seq;
            self.requested.set(i, start != self.starts.len());
            if first == self.running.len()
                && start == self.starts.len()
                && m.last_wait == Wait::None
            {
                continue;
            }
            self.bids.push(Bid {
                row,
                running: first..self.running.len(),
                starts: start..self.starts.len(),
                left: u64::MAX - m.next_seq,
                previous: m.last_wait,
                wait: Wait::None,
                tank_output: !m.tanks_out.is_empty(),
                count: 0,
                on: 0..0,
            });
        }
    }

    pub fn grants(&mut self, loads: &[LoadReq], flows: &Allocation) {
        self.timed = false;
        self.commits = 0;
        self.on.clear();
        self.active.clear();
        self.overflow = false;
        self.started = false;
        for (index, bid) in self.bids.iter_mut().enumerate() {
            bid.wait = Wait::None;
            bid.count = 0;
            let from = self.on.len();
            let mut grant = |i: usize| {
                let result = &flows.loads[i];
                let ok = result.granted == loads[result.id].demand;
                if !ok && bid.wait == Wait::None {
                    bid.wait = result.wait;
                }
                ok
            };
            let mut active = false;
            for i in bid.running.clone() {
                let ok = grant(self.running_offset + i);
                self.on.push(ok);
                active |= ok;
            }
            for i in bid.starts.clone() {
                if grant(self.start_offset + i) {
                    bid.count += 1;
                    self.on.push(true);
                }
            }
            self.overflow |= bid.count > bid.left;
            self.started |= bid.count > 0;
            self.commits += usize::from(bid.count > 0 || bid.previous != bid.wait);
            bid.on = from..self.on.len();
            if active || bid.count > 0 {
                self.active.push(index);
            }
        }
        self.sealed &= !self.started;
    }

    pub fn commit(&mut self, cells: &[Cell]) {
        if self.commits == 0 {
            return;
        }
        for bid in &mut self.bids {
            if bid.count != 0 || bid.wait != bid.previous {
                let mut m = write_lock(&cells[bid.row]);
                if bid.count != 0 {
                    m.start(bid.count);
                    self.full
                        .set(bid.row % super::ROWS, m.batches.len() >= m.slots);
                }
                m.last_wait = bid.wait;
                bid.previous = bid.wait;
            }
        }
    }

    pub fn limits(&mut self, cells: &[Cell]) {
        self.timed = true;
        self.next = u64::MAX;
        self.safe = u64::MAX;
        for &idx in &self.active {
            let bid = &self.bids[idx];
            let (next, safe) = read_lock(&cells[bid.row]).event_limits(&self.on[bid.on.clone()]);
            self.next = self.next.min(next);
            self.safe = self.safe.min(safe);
        }
    }

    pub fn advance(&mut self, cells: &[Cell], dt: u64) {
        self.ordered.clear();
        for &idx in &self.active {
            let bid = &self.bids[idx];
            // 罐口由排产前的设备配置决定，完工边界只在顺序提交时取一次写锁。
            if dt >= self.next && bid.tank_output {
                self.ordered.push(idx);
                continue;
            }
            let mut m = write_lock(&cells[bid.row]);
            let on = &self.on[bid.on.clone()];
            // 未到本页最早完工点时只更新进度和能耗，跳过整页的完工扫描。
            if dt < self.next {
                m.progress(dt, on);
            } else {
                m.advance(dt, on);
                self.full
                    .set(bid.row % super::ROWS, m.batches.len() >= m.slots);
            }
        }
        if dt >= self.next {
            self.sealed = false;
        }
        self.next -= dt;
        self.safe -= dt;
    }

    pub fn finish(&mut self, cells: &[Cell], dt: u64) {
        for &idx in &self.ordered {
            let bid = &self.bids[idx];
            let mut m = write_lock(&cells[bid.row]);
            m.advance(dt, &self.on[bid.on.clone()]);
            self.full
                .set(bid.row % super::ROWS, m.batches.len() >= m.slots);
        }
    }
}
