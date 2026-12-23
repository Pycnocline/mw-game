//! Many branching runs as one grid client (design: networks-from-blocks, step 6.3).
//!
//! The same idea as [`crate::links`]: the world driver holds one [`SharedTrees`] for good, and
//! whoever rebuilds the runs swaps the [`TreeLink`]s inside with [`TreeSet::replace`]. Cargo in
//! the retired links comes back with them.

use crate::client::Shared;
use crate::tree_link::TreeLink;
use mw_power::{LoadReq, Power as Watts, PowerClient};

/// The branching runs that run now, in a fixed order.
#[derive(Default)]
pub struct TreeSet {
    pub items: Vec<TreeLink>,
}

impl TreeSet {
    /// Swaps in new links and hands back the old ones, with their cargo.
    pub fn replace(&mut self, items: Vec<TreeLink>) -> Vec<TreeLink> {
        std::mem::replace(&mut self.items, items)
    }
}

impl PowerClient for TreeSet {
    fn requests(&self, now_ms: u64) -> Vec<LoadReq> {
        self.items.iter().flat_map(|l| l.requests(now_ms)).collect()
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        self.items
            .iter()
            .filter_map(|l| l.next_event_ms(now_ms))
            .min()
    }

    fn deliver(&mut self, now_ms: u64) {
        for l in &mut self.items {
            l.deliver(now_ms);
        }
    }

    fn step(&mut self, now_ms: u64, granted: &[Watts]) {
        let mut at = 0;
        for l in &mut self.items {
            let n = l.requests(now_ms).len();
            l.step(now_ms, &granted[at..at + n]);
            at += n;
        }
    }

    fn supports_parallel_window(&self) -> bool {
        true
    }
}

/// The handle the driver holds. The rebuilder keeps a clone of the inner `Shared<TreeSet>`.
pub struct SharedTrees(pub Shared<TreeSet>);

impl PowerClient for SharedTrees {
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
