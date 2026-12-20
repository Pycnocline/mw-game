//! Source chamber: rods lose half their strength in whole steps, one step per
//! half-life; the chamber reports the sum.

/// A source rod: its starting strength and half-life in game milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rod {
    /// Strength when placed.
    pub initial: u64,
    /// Game milliseconds per halving; must be above 0.
    pub half_life_ms: u64,
}

impl Rod {
    /// Strength after `age_ms`: halves at each whole half-life, not between.
    pub fn strength(&self, age_ms: u64) -> u64 {
        let halves = age_ms / self.half_life_ms.max(1);
        self.initial.checked_shr(halves.min(63) as u32).unwrap_or(0)
    }
}

/// The chamber: rods with the game time each was placed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SourceChamber {
    rods: Vec<(Rod, u64)>,
}

impl SourceChamber {
    /// Places a rod at game time `now_ms`.
    pub fn place(&mut self, rod: Rod, now_ms: u64) {
        self.rods.push((rod, now_ms));
    }

    /// Rods inside.
    pub fn len(&self) -> usize {
        self.rods.len()
    }

    /// Whether the chamber is empty.
    pub fn is_empty(&self) -> bool {
        self.rods.is_empty()
    }

    /// Total radiation strength at `now_ms`.
    pub fn total(&self, now_ms: u64) -> u64 {
        self.rods
            .iter()
            .map(|(r, at)| r.strength(now_ms.saturating_sub(*at)))
            .sum()
    }
}
