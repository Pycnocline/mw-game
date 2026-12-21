//! Fluid meter cover, readout cover and switch cover.

use crate::store::Tank;

/// Most millilitres one meter action moves.
pub const FLUID_METER_MAX_ML: u32 = 4_000;
/// Milliseconds between two meter actions.
pub const FLUID_METER_INTERVAL_MS: u64 = 1_000;

/// How the fluid meter decides how much to move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FluidMode {
    /// Move until the target holds `ml`.
    TopUp(u32),
    /// Move exactly `ml` per action, or nothing when that is not possible.
    Exact(u32),
    /// Move everything above `ml` out of the source.
    Keep(u32),
}

impl FluidMode {
    /// Millilitres one action moves; capped by [`FLUID_METER_MAX_ML`], the
    /// source stock and the target room.
    pub fn plan(self, source_have: u32, target_have: u32, target_room: u32) -> u32 {
        let want = match self {
            FluidMode::TopUp(n) => n.saturating_sub(target_have),
            FluidMode::Exact(n) if source_have >= n && target_room >= n => n,
            FluidMode::Exact(_) => 0,
            FluidMode::Keep(n) => source_have.saturating_sub(n),
        };
        want.min(FLUID_METER_MAX_ML)
            .min(source_have)
            .min(target_room)
    }
}

/// The fluid meter cover: one action every [`FLUID_METER_INTERVAL_MS`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FluidMeter {
    /// What each action does.
    pub mode: FluidMode,
    next_ms: u64,
}

impl FluidMeter {
    /// A meter whose first action is due at one interval.
    pub fn new(mode: FluidMode) -> Self {
        Self {
            mode,
            next_ms: FLUID_METER_INTERVAL_MS,
        }
    }

    /// Runs every action due up to `until_ms` from `source` into `target`.
    /// A different fluid in the target stops the action. Returns ml moved.
    pub fn run(&mut self, until_ms: u64, source: &mut Tank, target: &mut Tank) -> u32 {
        let mut moved = 0;
        while self.next_ms <= until_ms {
            self.next_ms += FLUID_METER_INTERVAL_MS;
            let Some((fluid, have)) = source.contents() else {
                continue;
            };
            let (t_have, ok) = match target.contents() {
                Some((f, a)) => (a, f == fluid),
                None => (0, true),
            };
            if !ok {
                continue;
            }
            let n = self.mode.plan(have, t_have, target.space());
            if let Some((f, ml)) = source.drain(n) {
                moved += target.fill(f, ml).unwrap_or(0);
            }
        }
        moved
    }
}

/// What the readout cover shows: the count (items) or millilitres, and the
/// percentage of capacity rounded down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Readout {
    /// Items or millilitres inside.
    pub value: u32,
    /// Whole percent of capacity; 0 when the capacity is 0.
    pub percent: u32,
}

/// Reads a neighbouring container. Display only, it outputs no signal.
pub fn readout(value: u32, capacity: u32) -> Readout {
    let percent = if capacity == 0 {
        0
    } else {
        (u64::from(value.min(capacity)) * 100 / u64::from(capacity)) as u32
    };
    Readout { value, percent }
}

/// Switch cover: the machine works only while the signal strength (0 to 15)
/// reaches the threshold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwitchCover {
    /// Least strength that lets the machine work.
    pub threshold: u8,
}

impl SwitchCover {
    /// Whether the machine may work at `strength`.
    pub fn running(self, strength: u8) -> bool {
        strength >= self.threshold
    }

    /// Progress after `elapsed_ms` of game time: grows while running, stays
    /// as it was while stopped. Contents and progress are never lost.
    pub fn progress(self, strength: u8, progress_ms: u64, elapsed_ms: u64) -> u64 {
        progress_ms
            + if self.running(strength) {
                elapsed_ms
            } else {
                0
            }
    }
}
