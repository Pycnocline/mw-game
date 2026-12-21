//! Sweep, terminus and the network bridge.

use crate::supply::{sink_room, Sink};

/// Cycles through the kinds in a container, one kind per step.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sweeper {
    last: Option<u32>,
}

impl Sweeper {
    /// The next kind after the one swept last, wrapping around; kinds are
    /// taken in ascending item order. `None` when the container is empty.
    pub fn next_item(&mut self, contents: &[(u32, u32)]) -> Option<u32> {
        let mut kinds: Vec<u32> = contents.iter().filter(|c| c.1 > 0).map(|c| c.0).collect();
        kinds.sort_unstable();
        kinds.dedup();
        let pick = kinds
            .iter()
            .find(|k| self.last.is_none_or(|l| **k > l))
            .or(kinds.first())
            .copied();
        self.last = pick;
        pick
    }
}

/// The receiver nearest by route cost that has room for `count`.
pub fn nearest_sink(sinks: &[Sink], count: u32) -> Option<u32> {
    sinks
        .iter()
        .filter(|s| sink_room(s.room, s.in_flight) >= count)
        .min_by_key(|s| (s.cost, s.id))
        .map(|s| s.id)
}

/// The last landing spot of a network: takes only what nobody wants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Terminus {
    capacity: u32,
    stored: u32,
}

impl Terminus {
    /// An empty terminus holding up to `capacity` items.
    pub fn new(capacity: u32) -> Self {
        Self {
            capacity,
            stored: 0,
        }
    }

    /// Items held.
    pub fn stored(&self) -> u32 {
        self.stored
    }

    /// Whether the full-storage hint shows.
    pub fn is_full(&self) -> bool {
        self.stored >= self.capacity
    }

    /// Takes up to `count` items, but only when no receiver wants them
    /// (`anyone_wants`). Returns items taken.
    pub fn accept(&mut self, count: u32, anyone_wants: bool) -> u32 {
        if anyone_wants {
            return 0;
        }
        let n = count.min(self.capacity - self.stored);
        self.stored += n;
        n
    }
}

/// Where a packet goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dest {
    /// A receiver, by sink id.
    Sink(u32),
    /// The terminus.
    Terminus,
}

/// A receiver by the usual choice, else the terminus when it has room.
pub fn choose_dest(sinks: &[Sink], terminus: Option<&Terminus>, count: u32) -> Option<Dest> {
    if let Some(id) = crate::supply::choose_sink(sinks, count) {
        return Some(Dest::Sink(id));
    }
    terminus
        .filter(|t| t.capacity - t.stored >= count)
        .map(|_| Dest::Terminus)
}

/// How a network sees the shared container of a bridge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BridgeRole {
    /// A receiver for that network.
    Receiver,
    /// A supplier for that network.
    Supplier,
}

/// Lets two networks share one container: `into` sees it as a receiver and
/// `from` as a supplier. Cargo only changes hands inside the container.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bridge {
    /// Network that delivers into the container.
    pub into: u32,
    /// Network that takes out of the container.
    pub from: u32,
}

impl Bridge {
    /// A bridge between two different networks.
    pub fn new(into: u32, from: u32) -> Option<Self> {
        (into != from).then_some(Self { into, from })
    }

    /// The role of `network`, `None` when the bridge does not touch it.
    pub fn role(&self, network: u32) -> Option<BridgeRole> {
        match network {
            n if n == self.into => Some(BridgeRole::Receiver),
            n if n == self.from => Some(BridgeRole::Supplier),
            _ => None,
        }
    }
}
