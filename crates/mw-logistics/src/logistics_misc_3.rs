//! Misc logistics group 3 (`logistics-misc-3`): tiered tanks with their heat
//! rating, tank upgrade kits, the tank liner and the level gauge.
//!
//! Integer arithmetic only. Upgrading never loses liquid.

use crate::store::Tank;
use crate::tier::Heat;
use crate::{Blocked, FluidId};

/// Highest tank tier: t2, the steel tank.
pub const TANK_MAX_TIER: u8 = 2;

/// Capacity in millilitres of the tank at `tier`: ceramic 12,000, copper
/// 36,000, steel 96,000.
pub fn tank_capacity(tier: u8) -> Option<u32> {
    [12_000, 36_000, 96_000].get(usize::from(tier)).copied()
}

/// Hottest fluid the tank at `tier` takes. The liner of the same tier sets
/// it: ceramic ambient, copper medium (`Warm`), steel high (`Hot`).
pub fn tank_rating(tier: u8) -> Option<Heat> {
    [Heat::Ambient, Heat::Warm, Heat::Hot]
        .get(usize::from(tier))
        .copied()
}

/// A chest frame of tier `frame_tier` fits the chest of the same tier only.
pub fn frame_fits(frame_tier: u8, chest_tier: u8) -> bool {
    frame_tier == chest_tier && chest_tier <= 3
}

/// A new empty tank of `tier`.
pub fn new_tank(tier: u8) -> Option<Tank> {
    Some(Tank::new(tank_capacity(tier)?))
}

/// Fills a tank of `tier` with a fluid of `heat`. A fluid hotter than the
/// rating is refused with [`Blocked::TooHot`] and nothing moves.
pub fn fill_rated(
    tank: &mut Tank,
    tier: u8,
    fluid: FluidId,
    heat: Heat,
    ml: u32,
) -> Result<u32, Blocked> {
    if tank_rating(tier).is_none_or(|r| heat > r) {
        return Err(Blocked::TooHot);
    }
    tank.fill(fluid, ml)
}

/// Upgrade kit `kit_tier` (t0 or t1) rebuilds a tank of that tier one tier
/// up, in place, keeping the liquid. `None` when the tank is not of the
/// kit's tier (judged by capacity); the old tank is untouched.
pub fn upgrade_tank(old: &Tank, kit_tier: u8) -> Option<Tank> {
    if kit_tier >= TANK_MAX_TIER || tank_capacity(kit_tier)? != old.capacity() {
        return None;
    }
    let mut new = new_tank(kit_tier + 1)?;
    new.restore(old.contents());
    Some(new)
}

/// Level shown by a gauge window, in thousandths of capacity (rounded down).
pub fn gauge_permille(tank: &Tank) -> u32 {
    let cap = u64::from(tank.capacity());
    if cap == 0 {
        return 0;
    }
    (u64::from(tank.amount()) * 1_000 / cap) as u32
}
