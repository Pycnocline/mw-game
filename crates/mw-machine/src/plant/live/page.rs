//! 设备页重复使用连续请求表与授权位。只对领到电的设备求期限、推进进度。
use super::super::{parallel::Cell, read_lock, write_lock};
use super::{Policy, Recipe};
use mw_power::{Allocation, LoadReq, Wait};
use std::ops::Range;

struct Bid {
    row: usize,
    running: Range<usize>,
    starts: Range<usize>,
    left: u64,
    previous: Wait,
    wait: Wait,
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
    pub next: u64,
    pub safe: u64,
    bids: Vec<Bid>,
    proposed: Vec<(usize, Recipe, u64)>,
    retry: bool,
    inspect: Vec<usize>,
    full: Vec<bool>,
    requested: Vec<bool>,
    active: Vec<usize>,
    on: Vec<bool>,
    ordered: Vec<usize>,
}

impl Page {
    pub fn begin(&mut self) {
        self.full.clear();
        self.full.resize(self.ids.len(), false);
        self.inspect.clear();
        self.inspect.extend(0..self.ids.len());
        self.requested.resize(self.ids.len(), false);
    }

    pub fn orders(&mut self, cells: &[Cell], base: usize, policy: &Policy<'_>, retry: bool) {
        self.proposed.clear();
        self.retry = false;
        self.inspect.retain(|&i| {
            // 满槽设备只有完工才能重新接单。端口搬货不改变加工槽。
            if self.full[i] {
                return true;
            }
            let id = self.ids[i];
            let cell = &cells[base + i];
            let m = read_lock(cell);
            if m.batches.len() >= m.slots {
                self.full[i] = true;
                return true;
            }
            if m.remaining_batches() == 0 {
                if let Some((recipe, n)) = policy(id, &m) {
                    self.proposed.push((base + i, recipe, n));
                } else if m.batches.is_empty()
                    && m.last_wait == Wait::None
                    && m.tanks_in.is_empty()
                    && m.tanks_out.is_empty()
                    && std::sync::Arc::weak_count(cell) == 0
                    && std::sync::Arc::strong_count(cell) == 2
                {
                    // 仅有编号表和连续页两份引用。无在制、无外部输入、无申请，
                    // 本次独占推进内不会再变化。下次入口必须重查玩家操作。
                    return false;
                }
            } else if retry && !self.requested[i] {
                self.retry |= m.startable().is_ok();
            }
            true
        });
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
        self.bids.clear();
        self.starts.clear();
        self.running.clear();
        for &i in &self.inspect {
            let row = base + i;
            let m = read_lock(&cells[row]);
            let first = self.running.len();
            for batch in m.batches.iter() {
                self.running.push(m.load(0, batch.mode, batch.min_tier));
            }
            let start = self.starts.len();
            if let Ok(n) = m.startable() {
                let (mode, tier) = m.candidate().expect("startable order");
                self.starts
                    .extend(std::iter::repeat_n(m.load(0, mode, tier), n as usize));
            }
            self.requested[i] = start != self.starts.len();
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
                count: 0,
                on: 0..0,
            });
        }
    }

    pub fn grants(&mut self, loads: &[LoadReq], flows: &Allocation) {
        self.on.clear();
        self.active.clear();
        self.overflow = false;
        self.started = false;
        for (index, bid) in self.bids.iter_mut().enumerate() {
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
            bid.on = from..self.on.len();
            if active || bid.count > 0 {
                self.active.push(index);
            }
        }
    }

    pub fn commit(&self, cells: &[Cell]) {
        for bid in &self.bids {
            if bid.count != 0 || bid.wait != bid.previous {
                let mut m = write_lock(&cells[bid.row]);
                if bid.count != 0 {
                    m.start(bid.count);
                }
                m.last_wait = bid.wait;
            }
        }
    }

    pub fn limits(&mut self, cells: &[Cell]) {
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
            let mut m = write_lock(&cells[bid.row]);
            if !m.tanks_out.is_empty() && dt >= self.next {
                self.ordered.push(idx);
                continue;
            }
            m.advance(dt, &self.on[bid.on.clone()]);
            if dt >= self.next {
                self.full[bid.row % super::ROWS] = m.batches.len() >= m.slots;
            }
        }
    }

    pub fn finish(&mut self, cells: &[Cell], dt: u64) {
        for &idx in &self.ordered {
            let bid = &self.bids[idx];
            let mut m = write_lock(&cells[bid.row]);
            m.advance(dt, &self.on[bid.on.clone()]);
            self.full[bid.row % super::ROWS] = m.batches.len() >= m.slots;
        }
    }
}
