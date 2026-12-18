//! Pure state capture and restore for [`Furnace`], for versioned persistence.

use crate::furnace::{Furnace, Held, Run};
use mw_power::Energy;

/// Serializable snapshot of one active smelting station inside a [`Furnace`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FurnaceRunState {
    pub progress_ms: u64,
    pub locked_ms: u64,
}

/// Plain-data state of a [`Furnace`] excluding its fixed spec and recipe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FurnaceState {
    pub target_md: u64,
    pub temp_md: u64,
    pub left: u64,
    pub bricks: u32,
    pub started: u64,
    pub delivered: u64,
    pub runs: Vec<FurnaceRunState>,
    pub anchor: u64,
    pub held_heat: bool,
    pub held_hold: bool,
    pub held_runs: Vec<bool>,
    pub energy: Energy,
}

impl Furnace {
    /// Capture the mutable smelting state without cloning fixed hardware specs.
    pub fn capture(&self) -> FurnaceState {
        FurnaceState {
            target_md: self.target_md,
            temp_md: self.temp_md,
            left: self.left,
            bricks: self.bricks,
            started: self.started,
            delivered: self.delivered,
            runs: self
                .runs
                .iter()
                .map(|r| FurnaceRunState {
                    progress_ms: r.progress_ms,
                    locked_ms: r.locked_ms,
                })
                .collect(),
            anchor: self.anchor,
            held_heat: self.held.heat,
            held_hold: self.held.hold,
            held_runs: self.held.runs.clone(),
            energy: self.energy,
        }
    }

    /// Restore previously captured smelting state.
    pub fn restore(&mut self, s: FurnaceState) {
        self.target_md = s.target_md;
        self.temp_md = s.temp_md;
        self.left = s.left;
        self.bricks = s.bricks;
        self.started = s.started;
        self.delivered = s.delivered;
        self.runs = s
            .runs
            .into_iter()
            .map(|r| Run {
                progress_ms: r.progress_ms,
                locked_ms: r.locked_ms.max(1),
            })
            .collect();
        self.anchor = s.anchor;
        self.held = Held {
            heat: s.held_heat,
            hold: s.held_hold,
            runs: s.held_runs,
        };
        self.held.runs.resize(self.runs.len(), false);
        self.energy = s.energy;
    }
}
