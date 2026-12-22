//! Routed item transport. Install adjacent segments, attach a chest at
//! each endpoint, then send one packet per extraction request. Endpoints
//! sit on segments, so both ends count toward travel time. The simulation
//! owns the chests for the duration of attachment to protect reservations.
//! An ordinary break yields the removed packet to the caller. A sealed
//! segment can instead be reinstalled together with its progress.

mod advance;
mod dispatch;
mod paths;
mod reserve;
#[cfg(test)]
mod tests;

use crate::belt::Segment;
use crate::route::{RoundRobin, Topology};
use crate::store::{Chest, ItemStore};
use crate::{Blocked, Cell, ItemId, Stack};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packet {
    pub stack: Stack,
    pub origin: Cell,
    /// A destination is also an exclusive reservation for the whole stack.
    pub destination: Option<Cell>,
    pub returning: bool,
    pub elapsed_ms: u32,
    pub blocked: Option<Blocked>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Transit {
    packet: Packet,
    /// Remaining cells, next hop last. Invalidated on topology changes.
    route: Vec<Cell>,
}

/// A detached segment owns its contents. It no longer reserves any space.
#[derive(Debug)]
pub struct Removed {
    segment: Segment,
    packet: Option<Packet>,
}

impl Removed {
    pub fn contents(&self) -> Option<Packet> {
        self.packet
    }

    /// Unseal for pickup instead of reinstalling with cargo.
    pub fn unpack(self) -> (Segment, Option<Stack>) {
        (self.segment, self.packet.map(|p| p.stack))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Dock {
    chest: Chest,
    priority: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pipes {
    segments: BTreeMap<Cell, Segment>,
    docks: BTreeMap<Cell, Dock>,
    cargo: BTreeMap<Cell, Transit>,
    /// Incoming counts per destination and item, always equal to the packets.
    reserved: BTreeMap<Cell, BTreeMap<ItemId, u64>>,
    /// Installed since the last step. Packets have not looked at them yet.
    fresh: BTreeSet<Cell>,
    split: BTreeMap<Cell, RoundRobin>,
    merge: BTreeMap<Cell, RoundRobin>,
}

// Stable face numbers in lexicographic neighbor order, even at world bounds.
fn faces(c: Cell) -> impl Iterator<Item = (u32, Cell)> {
    (0..6u32).filter_map(move |face| {
        let mut n = c;
        let axis = face.min(5 - face) as usize;
        n[axis] = n[axis].checked_add(if face < 3 { -1 } else { 1 })?;
        Some((face, n))
    })
}

impl Topology for Pipes {
    fn neighbors(&self, cell: Cell, out: &mut Vec<Cell>) {
        if self.segments.contains_key(&cell) {
            out.extend(
                faces(cell)
                    .map(|(_, n)| n)
                    .filter(|n| self.segments.contains_key(n)),
            );
        }
    }
}

impl Pipes {
    pub fn install(&mut self, at: Cell, segment: Segment) -> bool {
        self.restore(
            at,
            Removed {
                segment,
                packet: None,
            },
        )
        .is_ok()
    }

    pub fn restore(&mut self, at: Cell, removed: Removed) -> Result<(), Removed> {
        let segment = removed.segment;
        if self.segments.contains_key(&at) || segment.packet == 0 || segment.service_ms == 0 {
            return Err(removed);
        }
        self.segments.insert(at, segment);
        if let Some(packet) = removed.packet {
            self.cargo.insert(
                at,
                Transit {
                    packet,
                    route: Vec::new(),
                },
            );
        }
        // Packets sent later see the segment anyway.
        if !self.cargo.is_empty() {
            self.fresh.insert(at);
        }
        Ok(())
    }

    pub fn remove(&mut self, at: Cell) -> Option<Removed> {
        let segment = self.segments.remove(&at)?;
        self.split.remove(&at);
        self.merge.remove(&at);
        self.release(at);
        self.fresh.remove(&at);
        self.drop_paths_through(at);
        self.book(at, None);
        let packet = self.cargo.remove(&at).map(|t| Packet {
            destination: None,
            blocked: None,
            ..t.packet
        });
        Some(Removed { segment, packet })
    }

    /// A higher priority is preferred. None allows only extraction and returns.
    pub fn attach(&mut self, at: Cell, chest: Chest, priority: Option<u32>) -> Result<(), Chest> {
        if self.docks.contains_key(&at) {
            return Err(chest);
        }
        self.docks.insert(at, Dock { chest, priority });
        Ok(())
    }

    pub fn detach(&mut self, at: Cell) -> Option<Chest> {
        self.release(at);
        self.docks.remove(&at).map(|d| d.chest)
    }

    fn release(&mut self, destination: Cell) {
        for t in self
            .cargo
            .values_mut()
            .filter(|t| t.packet.destination == Some(destination))
        {
            t.packet.destination = None;
            t.route.clear();
        }
        self.reserved.remove(&destination);
    }

    pub fn chest(&self, at: Cell) -> Option<&Chest> {
        self.docks.get(&at).map(|d| &d.chest)
    }

    pub fn take(&mut self, at: Cell, item: ItemId, max: u32) -> Option<Stack> {
        self.docks.get_mut(&at)?.chest.take(max, &|id| id == item)
    }

    /// Returns the number actually accepted, leaving space for incoming items.
    pub fn give(&mut self, at: Cell, mut stack: Stack) -> u32 {
        stack.count = self.room(at, stack);
        self.docks.get_mut(&at).map_or(0, |d| d.chest.give(stack))
    }

    pub fn packets(&self) -> impl Iterator<Item = (Cell, Packet)> + '_ {
        self.cargo.iter().map(|(&at, t)| (at, t.packet))
    }

    /// Cancel delivery. A return waits for the origin to have room and a
    /// connected route. The packet still pays for every segment on the way.
    pub fn recall(&mut self, at: Cell) -> bool {
        if self.cargo.get(&at).is_none_or(|t| t.packet.returning) {
            return false;
        }
        self.book(at, None);
        let t = self.cargo.get_mut(&at).expect("checked above");
        t.packet.returning = true;
        t.route.clear();
        true
    }
}
