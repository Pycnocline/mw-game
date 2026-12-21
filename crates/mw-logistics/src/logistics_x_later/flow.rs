//! One-way direction, pickup, fluid filter and fluid extractor.

use crate::pump::{Drive, Power, MAX_TURNS, MOTOR_COST, PULSE_MS};
use crate::store::{ItemStore, Tank};
use crate::{Blocked, FluidId, Stack};

/// A one-way direction for the check pipe and the fluid valve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OneWay {
    toward: [i32; 3],
}

impl OneWay {
    /// An arrow along one axis; `None` unless `toward` is a unit step.
    pub fn new(toward: [i32; 3]) -> Option<Self> {
        let unit = toward.iter().map(|c| c.abs()).sum::<i32>() == 1;
        unit.then_some(Self { toward })
    }

    /// Whether cargo may move by `step` (target cell minus source cell).
    pub fn allows(&self, step: [i32; 3]) -> bool {
        step == self.toward
    }
}

/// Pickup pipe: takes dropped items into the line, never gives any out.
/// What the line refuses stays on the ground. Returns items taken.
pub fn absorb(drops: &mut Vec<Stack>, line: &mut dyn ItemStore) -> u32 {
    let mut taken = 0;
    for d in drops.iter_mut() {
        let put = line.give(*d);
        d.count -= put;
        taken += put;
    }
    drops.retain(|d| d.count > 0);
    taken
}

/// Fluid filter pipe: passes only whitelisted fluids.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FluidFilter {
    /// Fluids that pass.
    pub whitelist: Vec<FluidId>,
}

impl FluidFilter {
    /// Whether `fluid` passes. An empty whitelist passes nothing.
    pub fn passes(&self, fluid: FluidId) -> bool {
        self.whitelist.contains(&fluid)
    }
}

/// The first branch whose filter takes `fluid`: one trunk feeding several
/// tanks. `None` when no branch wants it.
pub fn pick_branch(branches: &[FluidFilter], fluid: FluidId) -> Option<usize> {
    branches.iter().position(|b| b.passes(fluid))
}

/// Fluid extractor pipe: pulls from a tank with the same three drives as
/// the item extractor, `ml` per pulse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FluidExtractor {
    /// Hand, clockwork or motor.
    pub drive: Drive,
    /// Millilitres one pulse moves.
    pub ml: u32,
    next_ms: u64,
}

impl FluidExtractor {
    /// An extractor created at game time `now_ms`; the first timed pulse
    /// comes one interval later.
    pub fn started(drive: Drive, ml: u32, now_ms: u64) -> Self {
        Self {
            drive,
            ml,
            next_ms: now_ms + PULSE_MS,
        }
    }

    /// Adds turns to a clockwork drive up to the limit; returns turns added.
    pub fn wind(&mut self, turns: u32, now_ms: u64) -> u32 {
        let Drive::Clockwork { turns: have } = &mut self.drive else {
            return 0;
        };
        let add = turns.min(MAX_TURNS - *have);
        if *have == 0 && add > 0 {
            self.next_ms = now_ms + PULSE_MS;
        }
        *have += add;
        add
    }

    /// One pull now. A pull that cannot happen costs no power and no turn.
    pub fn pulse(
        &mut self,
        src: &mut Tank,
        dst: &mut Tank,
        power: &mut dyn Power,
    ) -> Result<u32, Blocked> {
        if let Drive::Clockwork { turns: 0 } = self.drive {
            return Err(Blocked::NeedsWinding);
        }
        let (fluid, have) = src.contents().ok_or(Blocked::SourceEmpty)?;
        if dst.contents().is_some_and(|(f, _)| f != fluid) {
            return Err(Blocked::FluidMismatch);
        }
        let n = self.ml.min(have).min(dst.space());
        if n == 0 {
            return Err(Blocked::ReceiverFull);
        }
        if self.drive == Drive::Motor && !power.draw(MOTOR_COST) {
            return Err(Blocked::NoPower);
        }
        let (f, ml) = src.drain(n).ok_or(Blocked::SourceEmpty)?;
        let put = dst.fill(f, ml)?;
        debug_assert_eq!(put, ml, "room was checked first");
        if let Drive::Clockwork { turns } = &mut self.drive {
            *turns -= 1;
        }
        Ok(put)
    }

    /// Pulses at every due moment up to `until_ms` (clockwork and motor);
    /// the result does not depend on how the caller slices time. Returns ml moved.
    pub fn run(
        &mut self,
        until_ms: u64,
        src: &mut Tank,
        dst: &mut Tank,
        power: &mut dyn Power,
    ) -> u32 {
        let mut moved = 0;
        while self.drive != Drive::Hand
            && !matches!(self.drive, Drive::Clockwork { turns: 0 })
            && self.next_ms <= until_ms
        {
            self.next_ms += PULSE_MS;
            moved += self.pulse(src, dst, power).unwrap_or(0);
        }
        moved
    }
}
