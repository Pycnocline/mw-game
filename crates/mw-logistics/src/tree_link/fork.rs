//! The fork buffer and the stores that connect lines to it.

use super::TreeLink;
use crate::client::Shared;
use crate::junction::Junction;
use crate::net_tree::Start;
use crate::store::ItemStore;
use crate::{ItemId, Stack};
use std::sync::{Arc, Mutex};

/// One fork: the packet it holds and the exit chosen for it.
#[derive(Debug)]
pub(super) struct Buf {
    pub(super) held: Option<Stack>,
    pub(super) choice: Option<usize>,
    pub(super) junction: Junction,
    /// Whether each exit line can take a packet right now. Refreshed before every segment moves.
    pub(super) free: Vec<bool>,
}

pub(super) type ForkBuf = Arc<Mutex<Buf>>;

pub(super) fn lock(b: &ForkBuf) -> std::sync::MutexGuard<'_, Buf> {
    b.lock().unwrap_or_else(|e| e.into_inner())
}

/// The upstream line delivers into the fork.
pub(super) struct ForkIn(pub(super) ForkBuf);

impl ItemStore for ForkIn {
    fn give(&mut self, stack: Stack) -> u32 {
        let mut b = lock(&self.0);
        if b.held.is_some() {
            return 0;
        }
        b.held = Some(stack);
        b.choice = None;
        stack.count
    }
    fn take(&mut self, _: u32, _: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        None
    }
}

/// An exit line pulls from the fork, but only the packet meant for it.
pub(super) struct ForkOut(pub(super) ForkBuf, pub(super) usize);

impl ItemStore for ForkOut {
    /// Hands back what a limiter did not let through, so the fork keeps it for another exit.
    fn give(&mut self, stack: Stack) -> u32 {
        let mut b = lock(&self.0);
        if b.held.is_some() {
            return 0;
        }
        b.held = Some(stack);
        b.choice = None;
        stack.count
    }
    fn take(&mut self, max: u32, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        let mut b = lock(&self.0);
        let held = b.held.filter(|s| s.count <= max && filter(s.item))?;
        if b.choice.is_none() {
            let free = b.free.clone();
            b.choice = b.junction.choose(held.item, &|e| free[e]).ok();
        }
        if b.choice != Some(self.1) {
            return None;
        }
        b.held = None;
        b.choice = None;
        Some(held)
    }
}

/// A shared store used through a write lock for one call.
pub(super) struct Ref(pub(super) Shared<dyn ItemStore>);

impl ItemStore for Ref {
    fn give(&mut self, stack: Stack) -> u32 {
        self.0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .give(stack)
    }
    fn held(&self, item: ItemId) -> Option<u32> {
        self.0.read().unwrap_or_else(|e| e.into_inner()).held(item)
    }
    fn take(&mut self, max: u32, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        self.0
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .take(max, filter)
    }
}

impl TreeLink {
    /// Notes at every fork with a packet which exits could take it.
    pub(super) fn refresh_free(&self) {
        for (f, b) in &self.forks {
            let mut b = lock(b);
            // Only a held packet asks which exits are free.
            let Some(held) = b.held.map(|s| s.item) else {
                continue;
            };
            let mut k = 0;
            for (i, s) in self.segs.iter().enumerate() {
                if s.from == Start::Fork(*f) {
                    b.free[k] = self.lines[i].entry_free() && self.has_room(i, held);
                    k += 1;
                }
            }
        }
    }
}
