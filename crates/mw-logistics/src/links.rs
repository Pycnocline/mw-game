//! Many lines as one grid client.
//!
//! The world driver cannot remove a client once added, and the set of runs
//! changes whenever a player places or breaks a pipe. So the driver holds one
//! [`SharedLinks`] for good, and whoever rebuilds the runs swaps the lines
//! inside with [`LinkSet::replace`]. Cargo in the old lines comes back with
//! them, so a rebuild can return it instead of dropping it.

mod flow;
mod passive;
pub use flow::FluidSchedule;
pub use passive::PassiveItems;
use passive::Sleepers;

use crate::client::{FluidLink, ItemLink, Shared};
use crate::Stack;
use mw_power::{LoadReq, Power as Watts, PowerClient};

/// The lines that run now. Item lines come first in requests and grants.
#[derive(Default)]
pub struct LinkSet {
    pub items: Vec<ItemLink>,
    pub fluids: Vec<FluidLink>,
    // 无泵物品线休眠到下一段到期，带泵的线每次回调都处理。
    sleepers: Sleepers,
    // 流体线走到不再变化就休眠，储罐或端口授权变了才醒。
    flow: FluidSchedule,
    // 逐线轮询的对照模式，只给测试当参照。
    polling: bool,
}

impl LinkSet {
    /// A set with these lines.
    pub fn new(items: Vec<ItemLink>, fluids: Vec<FluidLink>) -> Self {
        Self {
            items,
            fluids,
            ..Self::default()
        }
    }

    /// A set that settles every line at every callback. Slower, and the
    /// reference the sleeping schedule must match.
    pub fn polling(items: Vec<ItemLink>, fluids: Vec<FluidLink>) -> Self {
        Self {
            items,
            fluids,
            polling: true,
            ..Self::default()
        }
    }

    /// Swaps in new lines and hands back the old ones, with their cargo.
    /// Sleeping lines are brought up to the current clock first.
    pub fn replace(
        &mut self,
        items: Vec<ItemLink>,
        fluids: Vec<FluidLink>,
    ) -> (Vec<ItemLink>, Vec<FluidLink>) {
        self.materialize();
        self.sleepers.reset(items.len());
        self.flow.reset(&fluids, |l| l.line.elapsed_ms());
        (
            std::mem::replace(&mut self.items, items),
            std::mem::replace(&mut self.fluids, fluids),
        )
    }

    /// Brings every sleeping line's in-segment progress up to the clock the
    /// set has been driven to, so that readers of `items` and `fluids` see the
    /// same lines as a polling set would. Touches no port.
    pub fn materialize(&mut self) {
        self.sleepers.materialize(&mut self.items);
        self.flow.materialize(&mut self.fluids);
    }

    fn deliver_items(&mut self, now_ms: u64) {
        if self.polling {
            for line in &mut self.items {
                line.deliver(now_ms);
            }
        } else {
            self.sleepers.advance(&mut self.items, now_ms);
        }
    }

    // 流体线不申请供电，推进和供电后的一步是同一件事。
    fn deliver_fluids(&mut self, now_ms: u64) {
        if self.polling {
            for line in &mut self.fluids {
                line.deliver(now_ms);
            }
            return;
        }
        if self.flow.len() > self.fluids.len() {
            self.flow = FluidSchedule::default();
        }
        if self.flow.len() < self.fluids.len() {
            self.flow.extend(&self.fluids, |l| l.line.elapsed_ms());
        }
        self.flow
            .advance(&mut self.fluids, now_ms, |_, line, dt| line.advance(dt));
    }
}

/// Takes all cargo out of retired item lines.
pub fn drain_cargo(old: &mut [ItemLink]) -> Vec<Stack> {
    old.iter_mut().flat_map(|l| l.line.drain()).collect()
}

impl PowerClient for LinkSet {
    fn requests(&self, now_ms: u64) -> Vec<LoadReq> {
        // 流体线从不申请供电。
        self.items.iter().flat_map(|l| l.requests(now_ms)).collect()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let items = if self.polling {
            self.items
                .iter()
                .filter_map(|l| l.next_event_ms(now_ms))
                .min()
        } else {
            self.sleepers.next_event_ms(&self.items, now_ms)
        };
        let fluids = if self.polling || self.flow.len() != self.fluids.len() {
            self.fluids
                .iter()
                .filter_map(|l| l.next_event_ms(now_ms))
                .min()
        } else {
            self.flow.next_event_ms(&self.fluids, now_ms)
        };
        items.into_iter().chain(fluids).min()
    }

    fn deliver(&mut self, now_ms: u64) {
        self.deliver_items(now_ms);
        self.deliver_fluids(now_ms);
    }

    fn step(&mut self, now_ms: u64, granted: &[Watts]) {
        let mut at = 0;
        if self.polling {
            for l in &mut self.items {
                let n = l.requests(now_ms).len();
                l.step(now_ms, &granted[at..at + n]);
                at += n;
            }
        } else {
            // 无泵线只推进，不申请供电；泵的脉冲按线序穿插在同一遍里。
            self.sleepers.advance_with(&mut self.items, now_ms, |l| {
                if l.pump.is_none() {
                    return l.deliver(now_ms);
                }
                let n = l.requests(now_ms).len();
                l.step(now_ms, &granted[at..at + n]);
                at += n;
            });
        }
        self.deliver_fluids(now_ms);
    }

    fn supports_parallel_window(&self) -> bool {
        true
    }
}

/// The handle the driver holds. The rebuilder keeps a clone of the inner
/// `Shared<LinkSet>`.
pub struct SharedLinks(pub Shared<LinkSet>);

impl PowerClient for SharedLinks {
    fn requests(&self, now_ms: u64) -> Vec<LoadReq> {
        self.0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .requests(now_ms)
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        self.0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .next_event_ms(now_ms)
    }

    fn deliver(&mut self, now_ms: u64) {
        self.0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .deliver(now_ms);
    }

    fn step(&mut self, now_ms: u64, granted: &[Watts]) {
        self.0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .step(now_ms, granted);
    }

    fn supports_parallel_window(&self) -> bool {
        self.0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .supports_parallel_window()
    }
}
