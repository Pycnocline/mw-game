//! Server room and research bench: racks make compute, a room short of cooling
//! only stops making it, and a scan spends compute and then unlocks a recipe
//! for good.

use std::collections::BTreeSet;

/// Compute per second of one rack in a level 1 room.
pub const RACK_COMPUTE_PER_S: u64 = 100;

/// A server room: its racks and whether cooling holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerRoom {
    /// Racks in the room.
    pub racks: u64,
    /// Cooling state; when false the room stops, nothing breaks.
    pub cooled: bool,
    milli: u64,
}

impl ServerRoom {
    /// A room of `racks` racks, cooled.
    pub fn new(racks: u64) -> Self {
        Self {
            racks,
            cooled: true,
            milli: 0,
        }
    }

    /// Compute made over `ms` game milliseconds; the fraction under one unit is
    /// carried, so splitting time never changes the total.
    pub fn produce(&mut self, ms: u64) -> u64 {
        if !self.cooled {
            return 0;
        }
        self.milli += self.racks * RACK_COMPUTE_PER_S * ms;
        let whole = self.milli / 1000;
        self.milli %= 1000;
        whole
    }
}

/// One scan: how much compute it still needs and which recipe it unlocks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scan {
    /// Recipe id unlocked on completion.
    pub recipe: String,
    /// Compute still to spend.
    pub left: u64,
}

/// Recipes unlocked by research; kept with the save, never removed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Unlocks {
    recipes: BTreeSet<String>,
}

impl Unlocks {
    /// Whether `recipe` is unlocked.
    pub fn has(&self, recipe: &str) -> bool {
        self.recipes.contains(recipe)
    }
}

/// Spends up to `available` compute on `scan`, returns how much was spent; on
/// completion the recipe joins `unlocks`.
pub fn spend(scan: &mut Scan, available: u64, unlocks: &mut Unlocks) -> u64 {
    if scan.left == 0 {
        return 0;
    }
    let used = available.min(scan.left);
    scan.left -= used;
    if scan.left == 0 {
        unlocks.recipes.insert(scan.recipe.clone());
    }
    used
}
