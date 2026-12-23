//! 把一次分配结果落到本页：哪些批次得电、开几批、还要不要排队。
use super::super::super::turns::{next_turn, shortage};
use super::super::super::{parallel::Cell, write_lock};
use super::Page;
use mw_power::{Allocation, LoadReq, Wait};

/// 一次分配的只读结果。`order` 在有机器排队时给出每个申请在排好队的表里的位置。
pub(in crate::plant::live) struct Granted<'a> {
    pub loads: &'a [LoadReq],
    pub flows: &'a Allocation,
    pub order: Option<&'a [usize]>,
    /// 是否开启缺电轮流开工。
    pub fair: bool,
}

impl Page {
    pub fn grants(&mut self, granted: &Granted<'_>) {
        self.timed = false;
        self.commits = 0;
        self.on.clear();
        self.active.clear();
        self.waiting.clear();
        self.idle_cooling.clear();
        self.overflow = false;
        self.started = false;
        self.turned = false;
        for (index, bid) in self.bids.iter_mut().enumerate() {
            bid.wait = Wait::None;
            bid.count = 0;
            let from = self.on.len();
            let grant = |i: usize, wait: &mut Wait| {
                let i = granted.order.map_or(i, |order| order[i]);
                let result = &granted.flows.loads[i];
                let ok = result.granted == granted.loads[result.id].demand;
                if !ok && *wait == Wait::None {
                    *wait = result.wait;
                }
                (ok, !ok && shortage(result.wait))
            };
            let mut active = false;
            for i in bid.running.clone() {
                let (ok, _) = grant(self.running_offset + i, &mut bid.wait);
                self.on.push(ok);
                active |= ok;
            }
            let mut short = false;
            for i in bid.starts.clone() {
                let (ok, lacking) = grant(self.start_offset + i, &mut bid.wait);
                short |= lacking;
                if ok {
                    bid.count += 1;
                    self.on.push(true);
                }
            }
            if granted.fair {
                let started = (!bid.starts.is_empty()).then_some(bid.count);
                bid.waited = next_turn(short, started, bid.turn);
            }
            let turned = bid.waited != bid.turn.waited_ms;
            self.turned |= turned;
            self.overflow |= bid.count > bid.left;
            self.started |= bid.count > 0;
            self.commits += usize::from(bid.count > 0 || bid.previous != bid.wait || turned);
            bid.on = from..self.on.len();
            if active || bid.count > 0 {
                self.active.push(index);
            } else if bid.cooling {
                self.idle_cooling.push(bid.row);
            }
            if bid.waited.is_some() {
                self.waiting.push(index);
            }
        }
        self.sealed &= !self.started;
    }

    pub fn commit(&mut self, cells: &[Cell]) {
        if self.commits == 0 {
            return;
        }
        for bid in &mut self.bids {
            let turned = bid.waited != bid.turn.waited_ms;
            if bid.count != 0 || bid.wait != bid.previous || turned {
                let mut m = write_lock(&cells[bid.row]);
                if bid.count != 0 {
                    m.start(bid.count);
                    let i = bid.row % super::super::ROWS;
                    self.full.set(i, m.batches.len() >= m.slots);
                    self.moved.set(i, true);
                }
                m.last_wait = bid.wait;
                bid.previous = bid.wait;
                bid.turn.waited_ms = bid.waited;
                m.turn = bid.turn;
            }
        }
    }
}
