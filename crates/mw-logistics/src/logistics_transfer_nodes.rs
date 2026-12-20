//! Transfer nodes group (`logistics-transfer-nodes`): the filter pipe, the
//! limiter pipe and the transfer node with its boost kits.
//!
//! Everything is integer and driven only by the caller's game time, so
//! slicing time differently gives the same result. Cargo never disappears:
//! what a destination refuses goes back into the source.

use crate::belt::PACKET;
use crate::store::{Chest, ItemStore};
use crate::{Blocked, ItemId, Stack};

/// Most whitelist entries a filter pipe holds.
pub const FILTER_MAX: usize = 9;
/// Base interval between two pulls of a transfer node, in milliseconds.
pub const NODE_INTERVAL_MS: u64 = 1_000;
/// Time each boost kit takes off the interval, in milliseconds.
pub const BOOST_STEP_MS: u64 = 250;
/// Most boost kits one node takes.
pub const BOOST_MAX: u8 = 3;

/// The whitelist already holds [`FILTER_MAX`] items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FilterFull;

/// Filter pipe: only items on the whitelist pass.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PipeFilter {
    allow: Vec<ItemId>,
}

impl PipeFilter {
    /// Builds a filter; duplicates collapse, more than nine kinds is refused.
    pub fn new(items: &[ItemId]) -> Result<Self, FilterFull> {
        let mut f = Self::default();
        for &i in items {
            f.add(i)?;
        }
        Ok(f)
    }

    /// Adds one item to the whitelist. Adding a listed item changes nothing.
    pub fn add(&mut self, item: ItemId) -> Result<(), FilterFull> {
        if self.allow.contains(&item) {
            return Ok(());
        }
        if self.allow.len() >= FILTER_MAX {
            return Err(FilterFull);
        }
        self.allow.push(item);
        Ok(())
    }

    /// Whether the item may pass. An empty whitelist passes nothing.
    pub fn passes(&self, item: ItemId) -> bool {
        self.allow.contains(&item)
    }

    /// Number of listed items.
    pub fn len(&self) -> usize {
        self.allow.len()
    }

    /// True when nothing is listed.
    pub fn is_empty(&self) -> bool {
        self.allow.is_empty()
    }
}

/// Limiter pipe: the container behind it keeps at most `cap` of each item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limiter {
    /// Most of one item kind the container behind may hold.
    pub cap: u32,
}

impl Limiter {
    /// How many of `count` may pass when the container already holds `have`.
    pub fn admit(&self, have: u32, count: u32) -> u32 {
        count.min(self.cap.saturating_sub(have))
    }

    /// Same as [`Limiter::admit`], reading `have` from a chest.
    pub fn admit_into(&self, chest: &Chest, stack: Stack) -> u32 {
        self.admit(chest.count_of(stack.item), stack.count)
    }
}

/// Interval of a node carrying `kits` boost kits; kits beyond three do nothing.
pub fn interval_ms(kits: u8) -> u64 {
    NODE_INTERVAL_MS - BOOST_STEP_MS * u64::from(kits.min(BOOST_MAX))
}

/// One finished pull, for the caller to log or draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moved {
    /// Game time of the pull.
    pub at_ms: u64,
    /// Destination that took the packet.
    pub dest: u32,
    /// What moved.
    pub stack: Stack,
}

/// What the probe tool shows for a node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProbeReport {
    /// Destination ids in priority order.
    pub destinations: Vec<u32>,
    /// Current interval between pulls.
    pub interval_ms: u64,
    /// Why the last pull moved nothing, if it did not.
    pub waiting: Option<Blocked>,
}

/// Transfer node: sits on a source container and pulls one packet per
/// interval into the first destination in its ordered list that has room.
#[derive(Clone, Debug)]
pub struct TransferNode {
    order: Vec<u32>,
    kits: u8,
    next_ms: u64,
    waiting: Option<Blocked>,
}

impl TransferNode {
    /// A node whose first pull happens one interval after `start_ms`.
    pub fn new(start_ms: u64) -> Self {
        Self {
            order: Vec::new(),
            kits: 0,
            next_ms: start_ms + NODE_INTERVAL_MS,
            waiting: None,
        }
    }

    /// Appends a destination; an id already listed keeps its place.
    pub fn add_destination(&mut self, id: u32) {
        if !self.order.contains(&id) {
            self.order.push(id);
        }
    }

    /// Removes a destination from the list.
    pub fn remove_destination(&mut self, id: u32) {
        self.order.retain(|&d| d != id);
    }

    /// Moves a listed destination to `index` (clamped to the end).
    pub fn move_destination(&mut self, id: u32, index: usize) {
        if let Some(p) = self.order.iter().position(|&d| d == id) {
            self.order.remove(p);
            self.order.insert(index.min(self.order.len()), id);
        }
    }

    /// Fits one more boost kit. Returns false at three.
    pub fn add_kit(&mut self) -> bool {
        if self.kits >= BOOST_MAX {
            return false;
        }
        self.kits += 1;
        true
    }

    /// What the probe shows right now.
    pub fn probe(&self) -> ProbeReport {
        ProbeReport {
            destinations: self.order.clone(),
            interval_ms: interval_ms(self.kits),
            waiting: self.waiting,
        }
    }

    /// Runs every pull due up to and including `now_ms`. `dests` pairs ids
    /// with their stores; ids not in the list are never touched.
    pub fn advance(
        &mut self,
        now_ms: u64,
        source: &mut dyn ItemStore,
        dests: &mut [(u32, &mut dyn ItemStore)],
    ) -> Vec<Moved> {
        let mut out = Vec::new();
        while self.next_ms <= now_ms {
            let at_ms = self.next_ms;
            self.next_ms += interval_ms(self.kits);
            let Some(stack) = source.take(PACKET, &|_| true) else {
                self.waiting = Some(Blocked::SourceEmpty);
                continue;
            };
            let mut left = stack;
            for id in &self.order {
                let Some((_, store)) = dests.iter_mut().find(|(d, _)| d == id) else {
                    continue;
                };
                let n = store.give(left);
                if n > 0 {
                    out.push(Moved {
                        at_ms,
                        dest: *id,
                        stack: Stack { count: n, ..left },
                    });
                }
                left.count -= n;
                if left.count == 0 {
                    break;
                }
            }
            if left.count > 0 {
                source.give(left);
            }
            self.waiting = (left.count == stack.count).then_some(Blocked::ReceiverFull);
        }
        out
    }
}
