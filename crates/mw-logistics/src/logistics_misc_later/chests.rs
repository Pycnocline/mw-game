//! Vacuum chest, display chest, blast chest and tank, buffer chests.

use crate::store::{Chest, ItemStore, Tank};
use crate::tier::Heat;
use crate::{Cell, ItemId, Stack};
use mw_coord::coord;

use super::craft::ListCard;

/// Slots of the vacuum chest.
pub const VACUUM_SLOTS: usize = 27;
/// Milliseconds between two vacuum pulls.
pub const VACUUM_INTERVAL_MS: u64 = 500;
/// Vacuum reach, in cells (largest axis distance).
pub const VACUUM_RANGE: i32 = 6;
/// Slots of the display chest.
pub const DISPLAY_SLOTS: usize = 24;
/// Item kinds the display chest shows on its front.
pub const DISPLAY_ICONS: usize = 9;
/// Slots of the blast chest.
pub const BLAST_CHEST_SLOTS: usize = 54;
/// Millilitres of the blast tank.
pub const BLAST_TANK_ML: u32 = 36_000;
/// Hottest fluid the blast tank takes (medium heat).
pub const BLAST_TANK_RATING: Heat = Heat::Warm;
/// Groups of 64 items a buffer chest holds at tier 0 to 3.
pub const BUFFER_GROUPS: [usize; 4] = [1, 2, 4, 9];
/// Items per second a buffer chest releases at tier 0 to 3.
pub const BUFFER_PER_S: [u32; 4] = [4, 8, 16, 32];
/// Items in one buffer group.
pub const BUFFER_GROUP_ITEMS: u32 = 64;
/// Milliseconds between two buffer chest releases.
pub const BUFFER_TICK_MS: u64 = 250;

/// The vacuum chest: pulls dropped items from nearby, never throws any out.
#[derive(Clone, Debug)]
pub struct VacuumChest {
    /// The 27 slots.
    pub chest: Chest,
    /// Optional kinds it may pull; `None` pulls everything.
    pub filter: Option<ListCard>,
    next_ms: u64,
}

impl VacuumChest {
    /// An empty vacuum chest created at game time `now_ms`.
    pub fn new(stack_limit: u32, now_ms: u64) -> Self {
        Self {
            chest: Chest::new(VACUUM_SLOTS, stack_limit),
            filter: None,
            next_ms: now_ms + VACUUM_INTERVAL_MS,
        }
    }

    /// Runs every pull due up to `until_ms` for a chest standing at `at`.
    /// Drops within [`VACUUM_RANGE`] and passing the filter go in; when the
    /// chest is full it stops pulling. Returns items pulled.
    pub fn run(&mut self, until_ms: u64, at: Cell, drops: &mut Vec<(Cell, Stack)>) -> u32 {
        let mut pulled = 0;
        while self.next_ms <= until_ms {
            self.next_ms += VACUUM_INTERVAL_MS;
            for (cell, d) in drops.iter_mut() {
                let near = (0..3).all(|i| (cell[i] - at[i]).abs() <= coord(VACUUM_RANGE));
                if !near || self.filter.as_ref().is_some_and(|f| !f.contains(d.item)) {
                    continue;
                }
                let put = self.chest.give(*d);
                d.count -= put;
                pulled += put;
            }
            drops.retain(|(_, d)| d.count > 0);
        }
        pulled
    }
}

/// The first [`DISPLAY_ICONS`] item kinds in slot order, for the front icons.
pub fn front_icons(chest: &Chest) -> Vec<ItemId> {
    let mut icons = Vec::new();
    for s in chest.slots().iter().flatten() {
        if !icons.contains(&s.item) && icons.len() < DISPLAY_ICONS {
            icons.push(s.item);
        }
    }
    icons
}

/// What a blast wave does to a container.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlastOutcome {
    /// The box breaks and its contents scatter.
    Scatters,
    /// Box and contents stay whole.
    Intact,
}

/// Chest and tank models that differ in blast behaviour and linking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    /// An ordinary container.
    Plain,
    /// A blast chest or blast tank.
    Blast,
}

impl Model {
    /// Result of being caught in a blast.
    pub fn blast_outcome(self) -> BlastOutcome {
        match self {
            Model::Plain => BlastOutcome::Scatters,
            Model::Blast => BlastOutcome::Intact,
        }
    }

    /// Whether two tanks may be joined into one: never across models.
    pub fn can_link(self, other: Model) -> bool {
        self == other
    }
}

/// An empty blast chest.
pub fn blast_chest(stack_limit: u32) -> Chest {
    Chest::new(BLAST_CHEST_SLOTS, stack_limit)
}

/// An empty blast tank.
pub fn blast_tank() -> Tank {
    Tank::new(BLAST_TANK_ML)
}

/// Buffer chest: takes cargo in, lets it out at a fixed rate, so a fast
/// upstream does not flood a slow downstream.
#[derive(Clone, Debug)]
pub struct BufferChest {
    tier: usize,
    chest: Chest,
    next_ms: u64,
}

impl BufferChest {
    /// A buffer chest of `tier` (0 to 3) created at `now_ms`.
    pub fn new(tier: u8, now_ms: u64) -> Option<Self> {
        let tier = usize::from(tier);
        let groups = *BUFFER_GROUPS.get(tier)?;
        Some(Self {
            tier,
            chest: Chest::new(groups, BUFFER_GROUP_ITEMS),
            next_ms: now_ms + BUFFER_TICK_MS,
        })
    }

    /// Items it holds when full.
    pub fn capacity(&self) -> u32 {
        BUFFER_GROUPS[self.tier] as u32 * BUFFER_GROUP_ITEMS
    }

    /// Items inside.
    pub fn total(&self) -> u32 {
        self.chest.total()
    }

    /// Takes cargo in; returns how much fitted.
    pub fn give(&mut self, stack: Stack) -> u32 {
        self.chest.give(stack)
    }

    /// Releases the rate's share into `down` at every 250 ms tick up to
    /// `until_ms`; what `down` refuses stays here. Returns items released.
    pub fn run(&mut self, until_ms: u64, down: &mut dyn ItemStore) -> u32 {
        let mut out = 0;
        while self.next_ms <= until_ms {
            self.next_ms += BUFFER_TICK_MS;
            let budget = BUFFER_PER_S[self.tier] * BUFFER_TICK_MS as u32 / 1_000;
            if let Some(s) = self.chest.take(budget, &|_| true) {
                let put = down.give(s);
                if put < s.count {
                    self.chest.give(Stack {
                        item: s.item,
                        count: s.count - put,
                    });
                }
                out += put;
            }
        }
        out
    }
}
