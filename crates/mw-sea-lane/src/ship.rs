//! 一艘货船的往返：卸货、装货、开船、靠岸。

use std::cmp::Reverse;

use crate::port::{put, take, total, Port, Stock, YARD};
use crate::TICK_MS;

/// 一箱最多装多少件，一箱只装一种货（暂定）。
pub const BOX: u64 = 64;
/// 一艘船装多少件（暂定，64 箱）。
pub const HOLD: u64 = 64 * BOX;
/// 装了货但没装满时，多久没有新货就开船（暂定）。
pub const PATIENCE_MS: u64 = 20_000;
/// 一台岸桥吊一箱要多少刻（暂定，4 秒）。
const LIFT: u64 = 80;

/// 船在做什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    /// 靠在 `at` 号码头卸货。
    Unload,
    /// 靠在 `at` 号码头装货；`idle` 是多少刻没有新货。
    Load {
        /// 没有新货的刻数。
        idle: u64,
    },
    /// 从 `at` 号码头开往另一头，还要走 `left` 刻。
    Sail {
        /// 剩下的刻数。
        left: u64,
    },
}

/// 航线上的船。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Ship {
    /// 靠在（或刚离开）航线的哪一头，0 或 1。
    pub at: u8,
    pub phase: Phase,
    /// 船上的货。
    pub hold: Stock,
    /// 岸桥攒下的工作量，满 [`LIFT`] 吊一箱。
    pub lift: u64,
}

impl Ship {
    /// 停在头一座码头的空船。
    pub fn new() -> Self {
        Self {
            at: 0,
            phase: Phase::Load { idle: 0 },
            hold: Stock::new(),
            lift: 0,
        }
    }

    /// 推进一刻。`here` 是船所在（或刚离开）的码头，`there` 是对岸，`sail` 是全程刻数。
    pub fn tick(&mut self, here: &mut Port, there: &Port, sail: u64) {
        match self.phase {
            Phase::Sail { left } if left > 1 => self.phase = Phase::Sail { left: left - 1 },
            Phase::Sail { .. } => {
                self.at ^= 1;
                self.lift = 0;
                self.phase = Phase::Unload;
            }
            Phase::Unload => {
                if self.hold.is_empty() {
                    self.phase = Phase::Load { idle: 0 };
                    return;
                }
                let free = YARD - total(&here.inbound).min(YARD);
                self.work(here.cranes, free > 0);
                while self.lift >= LIFT && self.unload_box(here) {
                    self.lift -= LIFT;
                }
            }
            Phase::Load { idle } => {
                let room = HOLD - total(&self.hold);
                self.work(here.cranes, room > 0 && !here.outbound.is_empty());
                let mut moved = false;
                while self.lift >= LIFT && self.load_box(here) {
                    self.lift -= LIFT;
                    moved = true;
                }
                let waiting = here.cranes > 0 && !here.outbound.is_empty();
                let idle = if moved || waiting { 0 } else { idle + 1 };
                self.phase = Phase::Load { idle };
                let full = total(&self.hold) == HOLD;
                let patient = idle * TICK_MS >= PATIENCE_MS;
                // 空船只在对岸有货等着、那边吊得动时才跑一趟。
                let called = there.cranes > 0 && !there.outbound.is_empty();
                if full || (patient && (!self.hold.is_empty() || called)) {
                    self.phase = Phase::Sail { left: sail };
                }
            }
        }
    }

    /// 岸桥正在吊箱子。
    pub fn lifting(&self) -> bool {
        self.lift > 0
    }

    /// 岸桥有活时攒工作量；没活时清零，不能提前攒着。
    fn work(&mut self, cranes: u32, busy: bool) {
        self.lift = if busy {
            self.lift + u64::from(cranes)
        } else {
            0
        };
    }

    fn unload_box(&mut self, here: &mut Port) -> bool {
        let free = YARD - total(&here.inbound).min(YARD);
        shift(&mut self.hold, &mut here.inbound, free)
    }

    fn load_box(&mut self, here: &mut Port) -> bool {
        let room = HOLD - total(&self.hold);
        shift(&mut here.outbound, &mut self.hold, room)
    }
}

/// 把堆得最多的一种货搬一箱过去（一样多时先搬编号小的），最多 `room` 件；搬不动返回 `false`。
/// 先搬多的，免得一种货源源不断时别的货永远轮不上。
fn shift(from: &mut Stock, to: &mut Stock, room: u64) -> bool {
    let most = from.iter().max_by_key(|&(&item, &n)| (n, Reverse(item)));
    let Some((&item, _)) = most else {
        return false;
    };
    let n = take(from, item, BOX.min(room));
    put(to, item, n);
    n > 0
}
