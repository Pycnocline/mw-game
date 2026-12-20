//! Tiered chests and their upgrade kits.

use crate::store::Chest;

/// Highest chest tier: t3, the steel cabinet.
pub const CHEST_MAX_TIER: u8 = 3;

/// Slots of the chest at `tier`: wood 24, then 36, 54 and 72.
pub fn chest_slots(tier: u8) -> Option<usize> {
    [24, 36, 54, 72].get(usize::from(tier)).copied()
}

/// Whether the carry hook may seal a chest of `tier`; only the steel cabinet.
pub fn can_seal(tier: u8) -> bool {
    tier == CHEST_MAX_TIER
}

/// Upgrade kit `kit_tier` (t0 to t2) rebuilds a chest of that tier one tier
/// up, in place, keeping every stack in its slot. `None` when the chest is
/// not of the kit's tier; the old chest is untouched either way.
pub fn upgrade_chest(old: &Chest, kit_tier: u8, stack_limit: u32) -> Option<Chest> {
    if kit_tier >= CHEST_MAX_TIER || chest_slots(kit_tier)? != old.slots().len() {
        return None;
    }
    let mut new = Chest::new(chest_slots(kit_tier + 1)?, stack_limit);
    for (i, s) in old.slots().iter().enumerate() {
        new.set_slot(i, *s);
    }
    Some(new)
}
