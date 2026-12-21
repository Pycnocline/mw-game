//! Later-phase structure rules of the industry core (group
//! `industry-structures-later`): hot ingots, the destroy port, nitrogen shield
//! gas and the observation window in a shell.
//!
//! Integer only and clock-free: a batch is a count, never a duration.
//! Temperatures are in millidegrees, as in `industry_structures_2`. Loss caps
//! and nitrogen use per batch are not in the design yet; see the shard README.

use crate::industry_structures_2::BATCHES_PER_BRICK;
use crate::{Blueprint, Cell, Slot};
use mw_world::BlockId;

/// Recipe temperature, in millidegrees, from which a product is a hot ingot.
pub const HOT_MDEG: u32 = 2_000_000;
/// Batches one more lining brick lasts when nitrogen shields the furnace.
pub const NITROGEN_EXTRA_BATCHES: u64 = 5;

/// Where an item is being put.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// A cooling position.
    Cooling,
    /// Any other position: a chest, a belt, a port.
    Other,
}

/// A product of a recipe, by its material.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Product {
    /// A plain ingot of the material.
    Ingot(String),
    /// A hot ingot of the material; cools into the plain ingot.
    Hot(String),
}

impl Product {
    /// The product of a recipe run at `recipe_mdeg`: 2,000 degrees and above
    /// gives a hot ingot, which carries its material mark.
    pub fn of(material: &str, recipe_mdeg: u32) -> Self {
        if recipe_mdeg >= HOT_MDEG {
            Self::Hot(material.to_owned())
        } else {
            Self::Ingot(material.to_owned())
        }
    }

    /// Whether `place` accepts it: a hot ingot goes into a cooling position only.
    pub fn fits(&self, place: Place) -> bool {
        matches!(self, Self::Ingot(_)) || place == Place::Cooling
    }

    /// Cools it; a hot ingot becomes the ingot of its material.
    pub fn cool(self) -> Self {
        match self {
            Self::Hot(m) => Self::Ingot(m),
            plain => plain,
        }
    }
}

/// What one batch did at the destroy port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    /// The batch is handed over: what the output took and what was destroyed.
    Done {
        /// Amount that went into the output.
        stored: u64,
        /// Amount destroyed, logged against the order.
        destroyed: u64,
    },
    /// The port is closed and the output cannot take the batch: the batch stops.
    Blocked,
}

/// The destroy port: closed by default. When open, a full output does not stop a
/// batch; the excess is destroyed and every batch's destroyed amount is logged.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VoidPort {
    /// Whether the port is switched on.
    pub enabled: bool,
    log: Vec<u64>,
}

impl VoidPort {
    /// Hands over a batch of `amount` to an output with `room`.
    pub fn deliver(&mut self, amount: u64, room: u64) -> Delivery {
        if amount <= room {
            self.log.push(0);
            return Delivery::Done {
                stored: amount,
                destroyed: 0,
            };
        }
        if !self.enabled {
            return Delivery::Blocked;
        }
        self.log.push(amount - room);
        Delivery::Done {
            stored: room,
            destroyed: amount - room,
        }
    }

    /// Destroyed amount of each delivered batch, in order.
    pub fn log(&self) -> &[u64] {
        &self.log
    }

    /// Total destroyed: the order's destroy-loss line.
    pub fn destroyed_total(&self) -> u64 {
        self.log.iter().sum()
    }
}

/// Lining wear with nitrogen: a brick is taken at the start of each window of
/// 20 batches, or 25 when nitrogen is flowing as the brick is taken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShieldedLiner {
    in_window: u64,
    window: u64,
    bricks_used: u64,
}

/// No lining brick for a new window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoBrick;

impl ShieldedLiner {
    /// Bricks taken so far.
    pub fn bricks_used(&self) -> u64 {
        self.bricks_used
    }

    /// Starts a batch. A new window takes one brick from `bricks`; with
    /// `nitrogen` on at that moment the window is 5 batches longer. On
    /// failure nothing changes.
    pub fn try_start(&mut self, bricks: &mut u64, nitrogen: bool) -> Result<(), NoBrick> {
        if self.in_window == self.window {
            *bricks = bricks.checked_sub(1).ok_or(NoBrick)?;
            self.bricks_used += 1;
            self.in_window = 0;
            self.window = BATCHES_PER_BRICK + if nitrogen { NITROGEN_EXTRA_BATCHES } else { 0 };
        }
        self.in_window += 1;
        Ok(())
    }
}

/// Vented nitrogen, kept as a loss line of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NitrogenLoss {
    vented_ml: u64,
}

impl NitrogenLoss {
    /// Vents `ml`, taking it from `tank`; returns what was actually vented.
    pub fn vent(&mut self, tank: &mut u64, ml: u64) -> u64 {
        let out = ml.min(*tank);
        *tank -= out;
        self.vented_ml += out;
        out
    }

    /// Total vented, in millilitres.
    pub fn vented_ml(&self) -> u64 {
        self.vented_ml
    }
}

/// A copy of `bp` whose shell cells also accept `window`. The window is a
/// transparent block; it fills a shell cell like any shell block, so the check
/// of whether a structure is formed does not change. Port cells are untouched.
pub fn with_window(bp: &Blueprint, window: BlockId) -> Blueprint {
    fn add(cells: &mut [Cell], window: BlockId) {
        for c in cells {
            if let Slot::Shell { allowed, .. } = &mut c.slot {
                if !allowed.contains(&window) {
                    allowed.push(window);
                }
            }
        }
    }
    let mut out = bp.clone();
    add(&mut out.cells, window);
    if let Some(t) = &mut out.telescope {
        add(&mut t.cells, window);
        add(&mut t.tail, window);
    }
    out
}
