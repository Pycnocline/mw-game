use crate::recipe::ItemId;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Slot {
    count: u32,
    reserved: u32,
    cap: u32,
}

/// Counts per item with a capacity. Reserved room is held for a running batch and
/// becomes stock exactly once when the batch finishes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Inventory {
    slots: BTreeMap<ItemId, Slot>,
    default_cap: u32,
}

impl Inventory {
    pub fn new(default_cap: u32) -> Self {
        Self {
            slots: BTreeMap::new(),
            default_cap,
        }
    }

    fn slot(&mut self, item: ItemId) -> &mut Slot {
        let cap = self.default_cap;
        self.slots.entry(item).or_insert(Slot {
            cap,
            ..Slot::default()
        })
    }

    pub fn set_capacity(&mut self, item: ItemId, cap: u32) {
        self.slot(item).cap = cap;
    }

    pub fn count(&self, item: ItemId) -> u32 {
        self.slots.get(&item).map_or(0, |s| s.count)
    }

    /// Items held in stock, ascending by id.
    pub fn items(&self) -> Vec<(ItemId, u32)> {
        self.slots
            .iter()
            .filter(|(_, s)| s.count > 0)
            .map(|(&i, s)| (i, s.count))
            .collect()
    }

    pub fn reserved(&self, item: ItemId) -> u32 {
        self.slots.get(&item).map_or(0, |s| s.reserved)
    }

    /// Room left after stock and reservations.
    pub fn space(&self, item: ItemId) -> u32 {
        self.slots.get(&item).map_or(self.default_cap, |s| {
            s.cap.saturating_sub(s.count + s.reserved)
        })
    }

    /// Accepts as much as fits and returns the amount taken.
    pub fn insert(&mut self, item: ItemId, n: u32) -> u32 {
        let taken = n.min(self.space(item));
        self.slot(item).count += taken;
        taken
    }

    pub fn extract(&mut self, item: ItemId, n: u32) -> u32 {
        let slot = self.slot(item);
        let taken = n.min(slot.count);
        slot.count -= taken;
        taken
    }

    /// Every slot as `(item, count, reserved, cap)`, ascending by item, for saving.
    pub(crate) fn raw_slots(&self) -> Vec<(ItemId, u32, u32, u32)> {
        self.slots
            .iter()
            .map(|(&i, s)| (i, s.count, s.reserved, s.cap))
            .collect()
    }

    /// Put a slot back exactly as saved. Stock plus reservation is clamped to the
    /// cap so a smaller cap in a newer build cannot break the invariant.
    pub(crate) fn restore_slot(&mut self, item: ItemId, count: u32, reserved: u32, cap: u32) {
        let reserved = reserved.min(cap);
        let count = count.min(cap - reserved);
        self.slots.insert(
            item,
            Slot {
                count,
                reserved,
                cap,
            },
        );
    }

    pub(crate) fn reserve(&mut self, item: ItemId, n: u32) {
        self.slot(item).reserved += n;
    }

    /// Turn a reservation into stock. Stock never exceeds capacity because the
    /// room was held.
    pub(crate) fn commit(&mut self, item: ItemId, n: u32) {
        let slot = self.slot(item);
        slot.reserved -= n;
        slot.count += n;
    }
}
