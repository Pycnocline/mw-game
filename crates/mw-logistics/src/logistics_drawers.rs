//! Drawer cabinet rules: per-slot capacity by slot count, depth kits, the hub
//! that feeds many cabinets, and the conversion drawer sharing one total.
//!
//! Counts are whole items. Nothing here destroys cargo; what a cabinet cannot
//! take stays with the caller.

use crate::store::ItemStore;
use crate::{Cell, ItemId, Stack};
use mw_coord::coord;
use std::collections::BTreeMap;

/// Base capacity of each slot of a cabinet with `slots` slots (1, 2 or 4).
pub fn base_capacity(slots: usize) -> Option<u32> {
    match slots {
        1 => Some(2_048),
        2 => Some(1_024),
        4 => Some(512),
        _ => None,
    }
}

/// Most depth kits one cabinet takes.
pub const MAX_DEPTH_KITS: u8 = 3;
/// Reach of a hub, in cells.
pub const HUB_RANGE: i32 = 12;
/// Most cabinets one hub connects.
pub const HUB_MAX_CABINETS: usize = 32;

/// Why a cabinet or hub change was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawerError {
    /// Slot count is not 1, 2 or 4.
    BadSlotCount,
    /// Already at [`MAX_DEPTH_KITS`].
    TooManyKits,
    /// The cabinet is farther than [`HUB_RANGE`] from the hub.
    OutOfRange,
    /// The hub already connects [`HUB_MAX_CABINETS`] cabinets.
    HubFull,
    /// The cabinet is already connected.
    AlreadyConnected,
}

/// A cabinet of 1, 2 or 4 slots, each holding one item kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawer {
    slots: Vec<Option<Stack>>,
    base: u32,
    kits: u8,
}

impl Drawer {
    /// An empty cabinet with `slots` slots.
    pub fn new(slots: usize) -> Result<Self, DrawerError> {
        let base = base_capacity(slots).ok_or(DrawerError::BadSlotCount)?;
        Ok(Self {
            slots: vec![None; slots],
            base,
            kits: 0,
        })
    }

    /// Fits a depth kit: every slot gains one more base capacity.
    pub fn add_depth_kit(&mut self) -> Result<(), DrawerError> {
        if self.kits >= MAX_DEPTH_KITS {
            return Err(DrawerError::TooManyKits);
        }
        self.kits += 1;
        Ok(())
    }

    /// Items one slot holds now.
    pub fn slot_capacity(&self) -> u32 {
        self.base * (1 + u32::from(self.kits))
    }

    /// The slots, each with its kind and count when used.
    pub fn slots(&self) -> &[Option<Stack>] {
        &self.slots
    }

    /// Items of `item` inside.
    pub fn count_of(&self, item: ItemId) -> u32 {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.item == item)
            .map(|s| s.count)
            .sum()
    }

    /// Whether some slot already holds `item`.
    pub fn has_kind(&self, item: ItemId) -> bool {
        self.slots.iter().flatten().any(|s| s.item == item)
    }

    /// Puts items into the slot already holding the kind, or (when
    /// `only_existing` is false) into one empty slot. One kind uses one slot. Returns items taken.
    pub fn insert(&mut self, item: ItemId, mut n: u32, only_existing: bool) -> u32 {
        let cap = self.slot_capacity();
        let start = n;
        for s in self.slots.iter_mut().flatten().filter(|s| s.item == item) {
            let put = n.min(cap - s.count);
            s.count += put;
            n -= put;
        }
        if !only_existing && n > 0 && !self.has_kind(item) {
            if let Some(slot) = self.slots.iter_mut().find(|s| s.is_none()) {
                let put = n.min(cap);
                *slot = Some(Stack { item, count: put });
                n -= put;
            }
        }
        start - n
    }
}

impl ItemStore for Drawer {
    fn give(&mut self, stack: Stack) -> u32 {
        self.insert(stack.item, stack.count, false)
    }

    fn take(&mut self, max: u32, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        let slot = self
            .slots
            .iter_mut()
            .find(|s| s.is_some_and(|s| filter(s.item)))?;
        let s = slot.as_mut()?;
        let n = max.min(s.count);
        s.count -= n;
        let out = Stack {
            item: s.item,
            count: n,
        };
        if s.count == 0 {
            *slot = None;
        }
        (n > 0).then_some(out)
    }

    fn peek(&self, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        self.slots
            .iter()
            .flatten()
            .find(|s| filter(s.item))
            .copied()
    }
}

/// Hub: connects cabinets within [`HUB_RANGE`] cells, up to [`HUB_MAX_CABINETS`].
/// It only feeds slots that already hold the kind, in connection order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hub {
    origin: Cell,
    members: Vec<Cell>,
}

impl Hub {
    /// A hub standing at `origin`.
    pub fn new(origin: Cell) -> Self {
        Self {
            origin,
            members: Vec::new(),
        }
    }

    /// Connected cabinet cells in connection order.
    pub fn members(&self) -> &[Cell] {
        &self.members
    }

    /// Connects the cabinet at `cell` (range is the largest axis distance).
    pub fn connect(&mut self, cell: Cell) -> Result<(), DrawerError> {
        let far = (0..3).any(|i| (cell[i] - self.origin[i]).abs() > coord(HUB_RANGE));
        if far {
            return Err(DrawerError::OutOfRange);
        }
        if self.members.contains(&cell) {
            return Err(DrawerError::AlreadyConnected);
        }
        if self.members.len() >= HUB_MAX_CABINETS {
            return Err(DrawerError::HubFull);
        }
        self.members.push(cell);
        Ok(())
    }

    /// Feeds `n` items of `item` into connected cabinets that already hold the
    /// kind. Returns how many were taken; the rest stays with the caller.
    pub fn insert(&self, world: &mut BTreeMap<Cell, Drawer>, item: ItemId, n: u32) -> u32 {
        let mut left = n;
        for cell in &self.members {
            if left == 0 {
                break;
            }
            if let Some(d) = world.get_mut(cell) {
                left -= d.insert(item, left, true);
            }
        }
        n - left
    }
}

/// Conversion drawer: two forms of one thing share one total, counted in the
/// small form. Only pairs convertible both ways with no remainder are accepted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConvertDrawer {
    small: ItemId,
    large: ItemId,
    ratio: u32,
    capacity: u32,
    total: u32,
}

impl ConvertDrawer {
    /// `ratio` small items make one large item. `None` unless the pair is
    /// lossless both ways: two distinct kinds and a ratio of at least 2.
    /// `capacity` is the shared total limit in small items.
    pub fn new(small: ItemId, large: ItemId, ratio: u32, capacity: u32) -> Option<Self> {
        (small != large && ratio >= 2).then_some(Self {
            small,
            large,
            ratio,
            capacity,
            total: 0,
        })
    }

    /// The shared total, in small items.
    pub fn total(&self) -> u32 {
        self.total
    }

    /// What each slot shows: small count and whole large count.
    pub fn shown(&self) -> (u32, u32) {
        (self.total, self.total / self.ratio)
    }

    /// Puts items in, as either form. Returns items taken of that form.
    pub fn insert(&mut self, item: ItemId, n: u32) -> u32 {
        let unit = match item {
            i if i == self.small => 1,
            i if i == self.large => self.ratio,
            _ => return 0,
        };
        let take = n.min((self.capacity - self.total) / unit);
        self.total += take * unit;
        take
    }

    /// Takes items out as either form, only whole items of that form.
    pub fn extract(&mut self, item: ItemId, n: u32) -> u32 {
        let unit = match item {
            i if i == self.small => 1,
            i if i == self.large => self.ratio,
            _ => return 0,
        };
        let take = n.min(self.total / unit);
        self.total -= take * unit;
        take
    }
}
