//! Later drawer rules: the hub relay, slim half-depth cabinets, the gauge kit,
//! the label key, the frame bench look and the trim.
//!
//! Counts are whole items. Nothing here destroys cargo; what a cabinet cannot
//! take stays with the caller. Slim cabinets follow the standard cabinet
//! rules (depth kits, hub feeding); only their base capacity differs.

mod look;
mod slim;

pub use look::*;
use mw_coord::coord;
pub use slim::*;

use crate::logistics_drawers::{Drawer, DrawerError, HUB_MAX_CABINETS, HUB_RANGE};
use crate::{Cell, ItemId};
use std::collections::BTreeMap;

/// Cells one hub relay adds to the hub reach.
pub const RELAY_EXTENSION: i32 = 6;

/// Hub reach for a hub at `origin`: relays touching the hub by a face, or
/// touching another counted relay, each add [`RELAY_EXTENSION`] cells.
/// `is_relay` says whether a cell holds a relay. Count is capped by the
/// search bound so a huge relay wall cannot stall the caller.
pub fn relay_reach(origin: Cell, is_relay: impl Fn(Cell) -> bool) -> i32 {
    const SEARCH_CAP: usize = 64;
    let mut seen: Vec<Cell> = vec![origin];
    let mut next = 0;
    let mut relays = 0;
    while next < seen.len() && relays < SEARCH_CAP {
        let c = seen[next];
        next += 1;
        for (axis, d) in (0..3).flat_map(|a| [(a, -1), (a, 1)]) {
            let mut n = c;
            n[axis] += d;
            if !seen.contains(&n) && is_relay(n) {
                seen.push(n);
                relays += 1;
            }
        }
    }
    HUB_RANGE + RELAY_EXTENSION * relays as i32
}

/// A cabinet a hub can feed: only slots that already hold the kind.
pub trait HubCabinet {
    /// Puts items into slots already holding `item`; returns items taken.
    fn feed_existing(&mut self, item: ItemId, n: u32) -> u32;
}

impl HubCabinet for Drawer {
    fn feed_existing(&mut self, item: ItemId, n: u32) -> u32 {
        self.insert(item, n, true)
    }
}

impl HubCabinet for SlimDrawer {
    fn feed_existing(&mut self, item: ItemId, n: u32) -> u32 {
        self.insert(item, n, true)
    }
}

/// What is placed next to the hub or a cabinet wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placed {
    /// A standard or slim cabinet: joins the hub, counts toward the limit.
    Cabinet,
    /// A trim strip: decoration only, never joins, takes no connection.
    Trim,
}

/// A hub with relays. Reach is [`HUB_RANGE`] plus [`RELAY_EXTENSION`] per
/// relay (largest axis distance); the limit stays [`HUB_MAX_CABINETS`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelayHub {
    origin: Cell,
    relays: u8,
    members: Vec<Cell>,
}

impl RelayHub {
    /// A hub at `origin` without relays.
    pub fn new(origin: Cell) -> Self {
        Self {
            origin,
            relays: 0,
            members: Vec::new(),
        }
    }

    /// Adds one relay next to the hub (or another relay); the caller checks
    /// the placement.
    pub fn add_relay(&mut self) {
        self.relays = self.relays.saturating_add(1);
    }

    /// Cells the hub reaches now.
    pub fn reach(&self) -> i32 {
        HUB_RANGE + RELAY_EXTENSION * i32::from(self.relays)
    }

    /// Connected cabinet cells in connection order.
    pub fn members(&self) -> &[Cell] {
        &self.members
    }

    /// Connects `placed` at `cell`. `Ok(true)` when a cabinet joined,
    /// `Ok(false)` for a trim (ignored, no connection used).
    pub fn connect(&mut self, cell: Cell, placed: Placed) -> Result<bool, DrawerError> {
        if placed == Placed::Trim {
            return Ok(false);
        }
        if (0..3).any(|i| (cell[i] - self.origin[i]).abs() > coord(self.reach())) {
            return Err(DrawerError::OutOfRange);
        }
        if self.members.contains(&cell) {
            return Err(DrawerError::AlreadyConnected);
        }
        if self.members.len() >= HUB_MAX_CABINETS {
            return Err(DrawerError::HubFull);
        }
        self.members.push(cell);
        Ok(true)
    }

    /// Feeds `n` items into connected cabinets already holding the kind, in
    /// connection order. Returns items taken; the rest stays with the caller.
    pub fn insert<C: HubCabinet>(
        &self,
        world: &mut BTreeMap<Cell, C>,
        item: ItemId,
        n: u32,
    ) -> u32 {
        let mut left = n;
        for cell in &self.members {
            if left == 0 {
                break;
            }
            if let Some(c) = world.get_mut(cell) {
                left -= c.feed_existing(item, left);
            }
        }
        n - left
    }
}
