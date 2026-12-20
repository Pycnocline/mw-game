//! Frequency storage, the zone relay and the mass vaults and tanks.

use crate::store::{Chest, Tank};
use crate::{FluidId, ItemId, Stack};
use std::collections::BTreeMap;

/// Slots of a frequency chest.
pub const FREQ_CHEST_SLOTS: usize = 18;
/// Millilitres of a frequency tank.
pub const FREQ_TANK_ML: u32 = 16_000;
/// Largest three-digit frequency code.
pub const FREQ_MAX: u16 = 999;
/// Highest mass storage level (t7).
pub const MASS_MAX_TIER: u8 = 7;

/// Everything stored under frequency codes. Chests with one code share one inventory.
#[derive(Clone, Debug)]
pub struct FreqStore {
    stack_limit: u32,
    chests: BTreeMap<u16, Chest>,
    tanks: BTreeMap<u16, Tank>,
}

impl FreqStore {
    /// `stack_limit` is the per-slot limit for chests, given by the item table.
    pub fn new(stack_limit: u32) -> Self {
        Self {
            stack_limit,
            chests: BTreeMap::new(),
            tanks: BTreeMap::new(),
        }
    }

    /// The shared chest of `code`; `None` above 999.
    pub fn chest(&mut self, code: u16) -> Option<&mut Chest> {
        (code <= FREQ_MAX).then(|| {
            let limit = self.stack_limit;
            self.chests
                .entry(code)
                .or_insert_with(|| Chest::new(FREQ_CHEST_SLOTS, limit))
        })
    }

    /// The shared tank of `code`; `None` above 999.
    pub fn tank(&mut self, code: u16) -> Option<&mut Tank> {
        (code <= FREQ_MAX).then(|| {
            self.tanks
                .entry(code)
                .or_insert_with(|| Tank::new(FREQ_TANK_ML))
        })
    }
}

/// Zone relays: a link across zones works when both zones have one.
#[derive(Clone, Debug, Default)]
pub struct Relays {
    zones: BTreeMap<u32, u32>,
}

impl Relays {
    /// Places a relay in `zone`.
    pub fn place(&mut self, zone: u32) {
        *self.zones.entry(zone).or_insert(0) += 1;
    }

    /// Removes one relay from `zone`, if any.
    pub fn remove(&mut self, zone: u32) {
        if let Some(n) = self.zones.get_mut(&zone) {
            *n -= 1;
            if *n == 0 {
                self.zones.remove(&zone);
            }
        }
    }

    /// Whether zones `a` and `b` are linked: different zones, one relay each.
    pub fn linked(&self, a: u32, b: u32) -> bool {
        a != b && self.zones.contains_key(&a) && self.zones.contains_key(&b)
    }
}

/// Item capacity of a mass vault at `tier`: 32,000, times 4 per level.
pub fn vault_capacity(tier: u8) -> Option<u32> {
    (tier <= MASS_MAX_TIER).then(|| 32_000 * 4u32.pow(u32::from(tier)))
}

/// Millilitre capacity of a mass tank at `tier`: 256,000, times 4 per level.
pub fn mass_tank_capacity(tier: u8) -> Option<u32> {
    (tier <= MASS_MAX_TIER).then(|| 256_000 * 4u32.pow(u32::from(tier)))
}

/// A mass vault holding one item kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MassVault {
    tier: u8,
    held: Option<Stack>,
}

impl MassVault {
    /// An empty vault of `tier` (0 to 7).
    pub fn new(tier: u8) -> Option<Self> {
        vault_capacity(tier)?;
        Some(Self { tier, held: None })
    }

    /// Current level.
    pub fn tier(&self) -> u8 {
        self.tier
    }

    /// Stored stack, if any.
    pub fn held(&self) -> Option<Stack> {
        self.held
    }

    /// Accepts what fits; a second item kind is refused.
    pub fn give(&mut self, item: ItemId, count: u32) -> u32 {
        let cap = vault_capacity(self.tier).unwrap_or(0);
        let have = self.held.map_or(0, |s| s.count);
        if self.held.is_some_and(|s| s.item != item) {
            return 0;
        }
        let n = count.min(cap - have);
        if n > 0 {
            self.held = Some(Stack {
                item,
                count: have + n,
            });
        }
        n
    }

    /// Removes up to `max`; an emptied vault forgets its item.
    pub fn take(&mut self, max: u32) -> Option<Stack> {
        let s = self.held.as_mut()?;
        let n = max.min(s.count);
        let out = Stack {
            item: s.item,
            count: n,
        };
        s.count -= n;
        if s.count == 0 {
            self.held = None;
        }
        (n > 0).then_some(out)
    }

    /// Upgrade kit `kit_tier` (t0 to t6) lifts a vault of that level one level,
    /// keeping its contents. Any other pairing is refused.
    pub fn upgrade(&mut self, kit_tier: u8) -> bool {
        if kit_tier >= MASS_MAX_TIER || kit_tier != self.tier {
            return false;
        }
        self.tier += 1;
        true
    }
}

/// A mass tank holding one fluid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MassTank {
    tier: u8,
    tank: Tank,
}

impl MassTank {
    /// An empty mass tank of `tier` (0 to 7).
    pub fn new(tier: u8) -> Option<Self> {
        Some(Self {
            tier,
            tank: Tank::new(mass_tank_capacity(tier)?),
        })
    }

    /// Current level.
    pub fn tier(&self) -> u8 {
        self.tier
    }

    /// The inner tank, for filling and draining.
    pub fn tank_mut(&mut self) -> &mut Tank {
        &mut self.tank
    }

    /// Stored fluid and amount.
    pub fn contents(&self) -> Option<(FluidId, u32)> {
        self.tank.contents()
    }

    /// Same rule as [`MassVault::upgrade`]; the liquid stays.
    pub fn upgrade(&mut self, kit_tier: u8) -> bool {
        if kit_tier >= MASS_MAX_TIER || kit_tier != self.tier {
            return false;
        }
        let kept = self.tank.contents();
        self.tier += 1;
        self.tank = Tank::new(mass_tank_capacity(self.tier).unwrap_or(0));
        self.tank.restore(kept);
        true
    }
}
