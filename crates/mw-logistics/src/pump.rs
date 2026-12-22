//! Pumps pull a packet from a source into a line, but only when driven.
//!
//! A pulse that cannot happen (entry busy, source empty, no power, no turns)
//! consumes nothing and is not saved up for later.

use crate::belt::Line;
use crate::store::{ItemStore, Nothing};
use crate::{Blocked, ItemId, Stack};

pub const PULSE_MS: u64 = 1_000;
pub const MAX_TURNS: u32 = 20;
pub const MOTOR_COST: u32 = 2;

/// Energy supply seen by a motor. The grid crate implements it later.
pub trait Power {
    /// Takes `units` if available, all or nothing.
    fn draw(&mut self, units: u32) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drive {
    /// One packet per call to [`Pump::pulse`].
    Hand,
    /// Wound by hand, releases one turn per [`PULSE_MS`].
    Clockwork { turns: u32 },
    /// Costs [`MOTOR_COST`] units per pulse, one pulse per [`PULSE_MS`].
    Motor,
}

#[derive(Clone, Debug)]
pub struct Pump {
    pub drive: Drive,
    /// Items it may pull. Empty means anything.
    pub whitelist: Vec<ItemId>,
    next_ms: u64,
}

impl Pump {
    pub fn new(drive: Drive) -> Self {
        Self {
            drive,
            whitelist: Vec::new(),
            next_ms: PULSE_MS,
        }
    }

    /// A pump of this drive created at game time `now_ms`: the first timed
    /// pulse comes one interval later, never in the past.
    pub fn started(drive: Drive, now_ms: u64) -> Self {
        Self {
            drive,
            whitelist: Vec::new(),
            next_ms: now_ms + PULSE_MS,
        }
    }

    /// Time of the next timed pulse, for saving.
    pub fn next_ms(&self) -> u64 {
        self.next_ms
    }

    /// Puts a saved pulse time back.
    pub fn set_next_ms(&mut self, next_ms: u64) {
        self.next_ms = next_ms;
    }

    /// Adds turns up to the limit and starts counting from `now_ms`.
    /// Returns the turns actually added.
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

    /// Next pulse time for clockwork and motor drives. `None` for a hand
    /// crank or a clockwork with no turns left.
    pub fn due_ms(&self) -> Option<u64> {
        match self.drive {
            Drive::Hand | Drive::Clockwork { turns: 0 } => None,
            _ => Some(self.next_ms),
        }
    }

    /// Marks the pulse due now as handled, whether or not it could happen.
    pub fn consume_due(&mut self) {
        self.next_ms += PULSE_MS;
    }

    /// One pull right now, at the line's current time.
    pub fn pulse(
        &mut self,
        line: &mut Line,
        src: &mut dyn ItemStore,
        power: &mut dyn Power,
    ) -> Result<Stack, Blocked> {
        if let Drive::Clockwork { turns: 0 } = self.drive {
            return Err(Blocked::NeedsWinding);
        }
        if !line.entry_free() {
            return Err(Blocked::ReceiverFull);
        }
        let wl = &self.whitelist;
        let pass = |i: ItemId| wl.is_empty() || crate::junction::listed(wl, i);
        let got = src
            .take(crate::belt::PACKET, &pass)
            .ok_or(Blocked::SourceEmpty)?;
        if self.drive == Drive::Motor && !power.draw(MOTOR_COST) {
            let back = src.give(got);
            debug_assert_eq!(back, got.count, "source must take back what it gave");
            return Err(Blocked::NoPower);
        }
        if let Err(s) = line.try_insert(got) {
            src.give(s);
            return Err(Blocked::ReceiverFull);
        }
        if let Drive::Clockwork { turns } = &mut self.drive {
            *turns -= 1;
        }
        Ok(got)
    }

    /// Runs the line up to `until_ms`, pulsing at every due moment for
    /// clockwork and motor drives. The result does not depend on how the
    /// caller slices time.
    pub fn run(
        &mut self,
        until_ms: u64,
        line: &mut Line,
        src: &mut dyn ItemStore,
        dst: &mut dyn ItemStore,
        power: &mut dyn Power,
    ) {
        while self.drive != Drive::Hand && self.next_ms <= until_ms {
            let due = self.next_ms;
            line.advance(due - line.now_ms(), &mut Nothing, dst);
            let _ = self.pulse(line, src, power);
            self.next_ms += PULSE_MS;
        }
        line.advance(until_ms - line.now_ms(), &mut Nothing, dst);
    }
}
