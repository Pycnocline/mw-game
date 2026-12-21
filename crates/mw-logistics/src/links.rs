//! Many lines as one grid client.
//!
//! The world driver cannot remove a client once added, and the set of runs
//! changes whenever a player places or breaks a pipe. So the driver holds one
//! [`SharedLinks`] for good, and whoever rebuilds the runs swaps the lines
//! inside with [`LinkSet::replace`]. Cargo in the old lines comes back with
//! them, so a rebuild can return it instead of dropping it.

mod passive;
pub use passive::PassiveItems;

use crate::client::{FluidLink, ItemLink, Shared};
use crate::Stack;
use mw_power::{LoadReq, Power as Watts, PowerClient};

/// The lines that run now. Item lines come first in requests and grants.
#[derive(Default)]
pub struct LinkSet {
    pub items: Vec<ItemLink>,
    pub fluids: Vec<FluidLink>,
}

impl LinkSet {
    /// Swaps in new lines and hands back the old ones, with their cargo.
    pub fn replace(
        &mut self,
        items: Vec<ItemLink>,
        fluids: Vec<FluidLink>,
    ) -> (Vec<ItemLink>, Vec<FluidLink>) {
        (
            std::mem::replace(&mut self.items, items),
            std::mem::replace(&mut self.fluids, fluids),
        )
    }
}

/// Takes all cargo out of retired item lines.
pub fn drain_cargo(old: &mut [ItemLink]) -> Vec<Stack> {
    old.iter_mut().flat_map(|l| l.line.drain()).collect()
}

impl PowerClient for LinkSet {
    fn requests(&self, now_ms: u64) -> Vec<LoadReq> {
        let items = self.items.iter().flat_map(|l| l.requests(now_ms));
        let fluids = self.fluids.iter().flat_map(|l| l.requests(now_ms));
        items.chain(fluids).collect()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let items = self.items.iter().filter_map(|l| l.next_event_ms(now_ms));
        let fluids = self.fluids.iter().filter_map(|l| l.next_event_ms(now_ms));
        items.chain(fluids).min()
    }

    fn deliver(&mut self, now_ms: u64) {
        for line in &mut self.items {
            line.deliver(now_ms);
        }
        for line in &mut self.fluids {
            line.deliver(now_ms);
        }
    }

    fn step(&mut self, now_ms: u64, granted: &[Watts]) {
        let mut at = 0;
        for l in &mut self.items {
            let n = l.requests(now_ms).len();
            l.step(now_ms, &granted[at..at + n]);
            at += n;
        }
        for l in &mut self.fluids {
            let n = l.requests(now_ms).len();
            l.step(now_ms, &granted[at..at + n]);
            at += n;
        }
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
}
