//! Slim half-depth cabinets.

use crate::logistics_drawers::{base_capacity, DrawerError, MAX_DEPTH_KITS};
use crate::store::ItemStore;
use crate::{ItemId, Stack};

/// Base capacity of each slot of a slim cabinet: half of the standard
/// cabinet with the same slot count (512 for two slots, 256 for four).
pub fn slim_base_capacity(slots: usize) -> Option<u32> {
    match slots {
        2 | 4 => base_capacity(slots).map(|c| c / 2),
        _ => None,
    }
}

/// A half-depth cabinet of 2 or 4 slots, each holding one item kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlimDrawer {
    slots: Vec<Option<Stack>>,
    base: u32,
    kits: u8,
}

impl SlimDrawer {
    /// An empty slim cabinet; `BadSlotCount` unless `slots` is 2 or 4.
    pub fn new(slots: usize) -> Result<Self, DrawerError> {
        let base = slim_base_capacity(slots).ok_or(DrawerError::BadSlotCount)?;
        Ok(Self {
            slots: vec![None; slots],
            base,
            kits: 0,
        })
    }

    /// Fits a depth kit (same rule as the standard cabinet).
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

    /// Items inside, all kinds.
    pub fn used(&self) -> u32 {
        self.slots.iter().flatten().map(|s| s.count).sum()
    }

    /// Items the whole cabinet holds when full.
    pub fn total_capacity(&self) -> u32 {
        self.slot_capacity() * self.slots.len() as u32
    }

    /// Puts items in; one kind uses one slot. Returns items taken.
    pub fn insert(&mut self, item: ItemId, mut n: u32, only_existing: bool) -> u32 {
        let cap = self.slot_capacity();
        let start = n;
        let has = self.slots.iter().flatten().any(|s| s.item == item);
        for s in self.slots.iter_mut().flatten().filter(|s| s.item == item) {
            let put = n.min(cap - s.count);
            s.count += put;
            n -= put;
        }
        if !only_existing && n > 0 && !has {
            if let Some(slot) = self.slots.iter_mut().find(|s| s.is_none()) {
                let put = n.min(cap);
                *slot = Some(Stack { item, count: put });
                n -= put;
            }
        }
        start - n
    }
}

impl ItemStore for SlimDrawer {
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
