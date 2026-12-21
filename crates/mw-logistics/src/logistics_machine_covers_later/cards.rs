//! Filter cards: the tag card (item categories) and the wear card
//! (durability bands). Both are matched against facts the caller supplies.

/// Most categories one tag card holds.
pub const TAG_CARD_MAX: usize = 9;

/// Whether a card lets matching items through or blocks them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListMode {
    /// Only matching items pass.
    Allow,
    /// Matching items are stopped.
    Deny,
}

/// Matches by the categories an item belongs to (ore, plate, fuel, ...).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagCard {
    categories: Vec<u32>,
    /// Allow-list or deny-list.
    pub mode: ListMode,
}

impl TagCard {
    /// An empty card in `mode`.
    pub fn new(mode: ListMode) -> Self {
        Self {
            categories: Vec::new(),
            mode,
        }
    }

    /// Adds a category; `false` when the card holds [`TAG_CARD_MAX`] already.
    /// Adding a present category is accepted and changes nothing.
    pub fn add(&mut self, category: u32) -> bool {
        if self.categories.contains(&category) {
            return true;
        }
        if self.categories.len() >= TAG_CARD_MAX {
            return false;
        }
        self.categories.push(category);
        true
    }

    /// The categories on the card.
    pub fn categories(&self) -> &[u32] {
        &self.categories
    }

    /// Whether an item in `item_categories` passes. An empty allow-card
    /// passes nothing, an empty deny-card passes everything.
    pub fn passes(&self, item_categories: &[u32]) -> bool {
        let hit = item_categories.iter().any(|c| self.categories.contains(c));
        (self.mode == ListMode::Allow) == hit
    }
}

/// A durability band, from remaining durability against the maximum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WearBand {
    /// Full durability.
    Intact,
    /// Less than a quarter left.
    UnderQuarter,
    /// Less than half left.
    UnderHalf,
}

impl WearBand {
    /// Whether `durability` out of `max` is in the band. `max == 0` matches
    /// nothing (the item has no durability).
    pub fn contains(self, durability: u32, max: u32) -> bool {
        let (d, m) = (u64::from(durability), u64::from(max));
        m > 0
            && match self {
                WearBand::Intact => d >= m,
                WearBand::UnderQuarter => d * 4 < m,
                WearBand::UnderHalf => d * 2 < m,
            }
    }
}

/// Matches by wear: passes items whose durability is in a chosen band.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WearCard {
    /// Bands that pass; an item in any of them passes.
    pub bands: Vec<WearBand>,
}

impl WearCard {
    /// Whether an item with `durability` of `max` passes.
    pub fn passes(&self, durability: u32, max: u32) -> bool {
        self.bands.iter().any(|b| b.contains(durability, max))
    }
}
