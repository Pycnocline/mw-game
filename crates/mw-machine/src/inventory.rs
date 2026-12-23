//! Inventory stock, capacity and reservations with stable per-item ordering.
use crate::recipe::ItemId;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Slot {
    count: u32,
    reserved: u32,
    cap: u32,
}

impl Slot {
    fn space(&self) -> u32 {
        self.cap.saturating_sub(self.count + self.reserved)
    }
}

// Keep a single item inline. A drained slot stays in memory but is not saved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Slots {
    #[default]
    Empty,
    One(ItemId, Slot),
    Many(BTreeMap<ItemId, Slot>),
}

impl Slots {
    fn get(&self, item: ItemId) -> Option<&Slot> {
        match self {
            Self::One(id, slot) if *id == item => Some(slot),
            Self::Many(slots) => slots.get(&item),
            _ => None,
        }
    }

    fn iter(&self) -> impl Iterator<Item = (&ItemId, &Slot)> {
        let (one, many) = match self {
            Self::Empty => (None, None),
            Self::One(id, slot) => (Some((id, slot)), None),
            Self::Many(slots) => (None, Some(slots.iter())),
        };
        one.into_iter().chain(many.into_iter().flatten())
    }
}

/// Counts per item with a capacity. Reserved room is held for a running batch and
/// becomes stock exactly once when the batch finishes.
#[derive(Clone, Debug, Default, Eq)]
pub struct Inventory {
    slots: Slots,
    default_cap: u32,
}

impl PartialEq for Inventory {
    fn eq(&self, other: &Self) -> bool {
        self.default_cap == other.default_cap
            && (self.slots == other.slots || self.raw_slots() == other.raw_slots())
    }
}

impl Inventory {
    pub fn new(default_cap: u32) -> Self {
        Self {
            slots: Slots::Empty,
            default_cap,
        }
    }

    fn slot(&mut self, item: ItemId) -> &mut Slot {
        let empty = Slot {
            cap: self.default_cap,
            ..Slot::default()
        };
        match self.slots {
            Slots::Empty => self.slots = Slots::One(item, empty),
            Slots::One(id, old) if id != item => {
                self.slots = Slots::Many(BTreeMap::from([(id, old)]));
            }
            _ => {}
        }
        match &mut self.slots {
            Slots::One(_, slot) => slot,
            Slots::Many(slots) => slots.entry(item).or_insert(empty),
            Slots::Empty => unreachable!("first slot created above"),
        }
    }

    /// Become equal to `other`, writing in place when both list the same items.
    pub(crate) fn copy_from(&mut self, other: &Self) {
        self.default_cap = other.default_cap;
        match (&mut self.slots, &other.slots) {
            (Slots::Many(to), Slots::Many(from)) if to.keys().eq(from.keys()) => {
                for (to, from) in to.values_mut().zip(from.values()) {
                    *to = *from;
                }
            }
            (to, from) => *to = from.clone(),
        }
    }

    /// Capacity a slot gets when nothing overrode it.
    pub(crate) fn default_cap(&self) -> u32 {
        self.default_cap
    }

    /// 这种物品最多放多少；没单独设过就是缺省容量。
    pub fn capacity(&self, item: ItemId) -> u32 {
        self.slots.get(item).map_or(self.default_cap, |s| s.cap)
    }

    pub fn set_capacity(&mut self, item: ItemId, cap: u32) {
        self.slot(item).cap = cap;
    }

    pub(crate) fn has_other_stock(&self, item: ItemId) -> bool {
        self.slots
            .iter()
            .any(|(&id, slot)| id != item && slot.count != 0)
    }

    pub fn count(&self, item: ItemId) -> u32 {
        self.slots.get(item).map_or(0, |s| s.count)
    }

    /// Items held in stock, ascending by id.
    pub fn items(&self) -> Vec<(ItemId, u32)> {
        self.stock().collect()
    }

    /// Borrow only nonempty slots in ascending item order without allocating.
    pub fn stock(&self) -> impl Iterator<Item = (ItemId, u32)> + '_ {
        self.slots
            .iter()
            .filter(|(_, s)| s.count > 0)
            .map(|(&i, s)| (i, s.count))
    }

    pub fn reserved(&self, item: ItemId) -> u32 {
        self.slots.get(item).map_or(0, |s| s.reserved)
    }

    /// Room left after stock and reservations.
    pub fn space(&self, item: ItemId) -> u32 {
        self.slots.get(item).map_or(self.default_cap, Slot::space)
    }

    /// Accepts as much as fits and returns the amount taken.
    pub fn insert(&mut self, item: ItemId, n: u32) -> u32 {
        let slot = self.slot(item);
        let taken = n.min(slot.space());
        slot.count += taken;
        taken
    }

    pub fn extract(&mut self, item: ItemId, n: u32) -> u32 {
        let slot = self.slot(item);
        let taken = n.min(slot.count);
        slot.count -= taken;
        taken
    }

    // Take from the lowest id below `end` that has stock, without creating
    // slots for the ids in between.
    pub(crate) fn take_first(&mut self, end: ItemId, max: u32) -> Option<(ItemId, u32)> {
        let first = self
            .slots
            .iter()
            .take_while(|&(&id, _)| id < end)
            .find(|(_, slot)| slot.count > 0 && max > 0)
            .map(|(&id, _)| id);
        first.map(|id| (id, self.extract(id, max)))
    }

    fn is_blank(&self, count: u32, reserved: u32, cap: u32) -> bool {
        count == 0 && reserved == 0 && cap == self.default_cap
    }

    /// Slots worth saving as `(item, count, reserved, cap)`, ascending by item.
    /// An empty slot at the default capacity says nothing and is left out.
    pub(crate) fn raw_slots(&self) -> Vec<(ItemId, u32, u32, u32)> {
        self.slots
            .iter()
            .filter(|(_, s)| !self.is_blank(s.count, s.reserved, s.cap))
            .map(|(&id, s)| (id, s.count, s.reserved, s.cap))
            .collect()
    }

    /// Put a slot back exactly as saved. Stock plus reservation is clamped to the
    /// cap so a smaller cap in a newer build cannot break the invariant.
    pub(crate) fn restore_slot(&mut self, item: ItemId, count: u32, reserved: u32, cap: u32) {
        let reserved = reserved.min(cap);
        let count = count.min(cap - reserved);
        // Older saves listed every blank slot; do not rebuild them.
        if self.is_blank(count, reserved, cap) && self.slots.get(item).is_none() {
            return;
        }
        *self.slot(item) = Slot {
            count,
            reserved,
            cap,
        };
    }

    // Apply a proven production counter. Preserve pre-existing reservations
    // and only reserve room for a batch not previously seen by this object.
    pub(crate) fn sync_stock(&mut self, item: ItemId, count: u32, reserve: u32) {
        let slot = self.slot(item);
        slot.reserved += reserve;
        // A reduced input cap can be below the stock already present. It
        // still allows withdrawals, but never a new deposit or reservation.
        debug_assert!(
            (reserve == 0 && count <= slot.count)
                || count
                    .checked_add(slot.reserved)
                    .is_some_and(|n| n <= slot.cap)
        );
        slot.count = count;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn promotion_preserves_reservations_capacity_and_save_order() {
        let mut inv = Inventory::new(10);
        assert_eq!(inv.space(7), 10);
        assert!(inv.raw_slots().is_empty());
        inv.set_capacity(7, 8);
        inv.reserve(7, 3);
        assert_eq!(inv.insert(7, 10), 5);
        assert_eq!(inv.raw_slots(), [(7, 5, 3, 8)]);
        assert_eq!(inv.count(1), 0);
        assert!(matches!(inv.slots, Slots::One(7, _)));

        assert_eq!(inv.insert(1, 11), 10);
        assert_eq!(inv.raw_slots(), [(1, 10, 0, 10), (7, 5, 3, 8)]);
        assert_eq!(inv.space(7), 0);
        inv.commit(7, 3);
        assert_eq!(inv.items(), [(1, 10), (7, 8)]);
        assert_eq!(inv.extract(7, 10), 8);
        assert_eq!(inv.items(), [(1, 10)]);
        assert_eq!(inv.raw_slots(), [(1, 10, 0, 10), (7, 0, 0, 8)]);

        let mut restored = Inventory::new(10);
        for (item, count, reserved, cap) in inv.raw_slots() {
            restored.restore_slot(item, count, reserved, cap);
        }
        assert_eq!(restored, inv);
    }

    #[test]
    fn blank_slots_are_neither_saved_nor_rebuilt() {
        let mut inv = Inventory::new(10);
        inv.reserve(500, 3);
        assert_eq!(inv.take_first(1024, 1), None);
        assert_eq!(inv.extract(7, 1), 0);
        assert_eq!(inv.raw_slots(), [(500, 0, 3, 10)]);
        let mut restored = Inventory::new(10);
        restored.restore_slot(2, 0, 0, 10);
        assert!(matches!(restored.slots, Slots::Empty));
        for (id, count, reserved, cap) in inv.raw_slots() {
            restored.restore_slot(id, count, reserved, cap);
        }
        assert_eq!(restored, inv);
        restored.commit(500, 3);
        assert_eq!(restored.take_first(500, 1), None);
        assert_eq!(restored.take_first(501, 1), Some((500, 1)));
        assert_eq!(restored.raw_slots(), [(500, 2, 0, 10)]);
    }

    #[test]
    fn restore_clamps_replaces_and_preserves_zero_slots() {
        let mut inv = Inventory::default();
        inv.restore_slot(0, 5, 2, 4);
        assert_eq!(inv.raw_slots(), [(0, 2, 2, 4)]);
        inv.restore_slot(0, 5, 7, 3);
        assert_eq!(inv.raw_slots(), [(0, 0, 3, 3)]);
        assert_eq!(inv.extract(9, 1), 0);
        assert_eq!(inv.raw_slots(), [(0, 0, 3, 3)]);
        inv.restore_slot(9, 3, 4, 6);
        assert_eq!(inv.raw_slots(), [(0, 0, 3, 3), (9, 2, 4, 6)]);
        assert_eq!(inv.space(1), 0);
    }
}
