//! Machine face covers: push covers (items), pump covers (fluids), the meter
//! cover, the signal cover and the settings copier.
//!
//! Covers move cargo on fixed 250 ms ticks of game time, so the result does
//! not depend on how the caller slices its updates. Cargo a receiver cannot
//! take goes back to the source; nothing is destroyed.

use crate::store::{ItemStore, Tank};
use crate::{FluidId, ItemId, Stack};

/// Length of one cover tick.
pub const TICK_MS: u64 = 250;
/// Highest cover tier (t0 to t3).
pub const MAX_COVER_TIER: u8 = 3;
/// Items per second at tier 0; doubles per tier.
pub const PUSH_BASE_PER_S: u32 = 4;
/// Millilitres per second at tier 0; doubles per tier.
pub const PUMP_BASE_ML_PER_S: u32 = 1_000;
/// Most items one meter action moves.
pub const METER_MAX: u32 = 16;
/// Highest signal strength.
pub const SIGNAL_MAX: u8 = 15;

/// Items per second of a push cover of `tier` (4, 8, 16, 32).
pub fn push_per_second(tier: u8) -> u32 {
    PUSH_BASE_PER_S << tier.min(MAX_COVER_TIER)
}

/// Millilitres per second of a pump cover of `tier` (1,000, 2,000, 4,000, 8,000).
pub fn pump_ml_per_second(tier: u8) -> u32 {
    PUMP_BASE_ML_PER_S << tier.min(MAX_COVER_TIER)
}

/// Which way a cover moves cargo, seen from the machine it sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// Machine to the neighbour.
    Push,
    /// Neighbour into the machine.
    Pull,
}

/// A push cover: moves items between the machine and the neighbour.
#[derive(Clone, Debug)]
pub struct PushCover {
    /// Tier 0 to 3.
    pub tier: u8,
    /// Push out or pull in.
    pub direction: Direction,
    /// Items it may move. Empty means anything.
    pub whitelist: Vec<ItemId>,
    next_ms: u64,
}

impl PushCover {
    /// A cover of `tier` (clamped to 3), first tick at 250 ms.
    pub fn new(tier: u8, direction: Direction) -> Self {
        Self {
            tier: tier.min(MAX_COVER_TIER),
            direction,
            whitelist: Vec::new(),
            next_ms: TICK_MS,
        }
    }

    /// Time of the next tick, in game milliseconds.
    pub fn next_ms(&self) -> u64 {
        self.next_ms
    }

    /// The same cover with its next tick at `ms`, for a host that rebuilds its
    /// covers and must keep each one's place in the tick schedule.
    pub fn resume_at(mut self, ms: u64) -> Self {
        self.next_ms = ms;
        self
    }

    /// Runs every tick due up to `until_ms`. Returns items moved.
    pub fn run(
        &mut self,
        until_ms: u64,
        machine: &mut dyn ItemStore,
        neighbour: &mut dyn ItemStore,
    ) -> u32 {
        let mut moved = 0;
        while self.next_ms <= until_ms {
            self.next_ms += TICK_MS;
            moved += match self.direction {
                Direction::Push => self.tick(machine, neighbour),
                Direction::Pull => self.tick(neighbour, machine),
            };
        }
        moved
    }

    fn tick(&self, src: &mut dyn ItemStore, dst: &mut dyn ItemStore) -> u32 {
        let mut budget = push_per_second(self.tier) * TICK_MS as u32 / 1_000;
        let wl = &self.whitelist;
        let pass = |i: ItemId| wl.is_empty() || wl.contains(&i);
        let mut moved = 0;
        while budget > 0 {
            let Some(got) = src.take(budget, &pass) else {
                break;
            };
            let took = dst.give(got);
            if took < got.count {
                src.give(Stack {
                    item: got.item,
                    count: got.count - took,
                });
                moved += took;
                break;
            }
            moved += took;
            budget -= took;
        }
        moved
    }
}

/// A pump cover: moves fluid between a machine tank and a neighbour tank.
#[derive(Clone, Debug)]
pub struct PumpCover {
    /// Tier 0 to 3.
    pub tier: u8,
    /// Push out or pull in.
    pub direction: Direction,
    next_ms: u64,
}

impl PumpCover {
    /// A cover of `tier` (clamped to 3), first tick at 250 ms.
    pub fn new(tier: u8, direction: Direction) -> Self {
        Self {
            tier: tier.min(MAX_COVER_TIER),
            direction,
            next_ms: TICK_MS,
        }
    }

    /// Time of the next tick, in game milliseconds.
    pub fn next_ms(&self) -> u64 {
        self.next_ms
    }

    /// The same cover with its next tick at `ms`, for a host that rebuilds its
    /// covers and must keep each one's place in the tick schedule.
    pub fn resume_at(mut self, ms: u64) -> Self {
        self.next_ms = ms;
        self
    }

    /// Runs every tick due up to `until_ms`. Returns millilitres moved.
    pub fn run(&mut self, until_ms: u64, machine: &mut Tank, neighbour: &mut Tank) -> u32 {
        let mut moved = 0;
        while self.next_ms <= until_ms {
            self.next_ms += TICK_MS;
            let (src, dst) = match self.direction {
                Direction::Push => (&mut *machine, &mut *neighbour),
                Direction::Pull => (&mut *neighbour, &mut *machine),
            };
            let budget = pump_ml_per_second(self.tier) * TICK_MS as u32 / 1_000;
            moved += move_fluid(src, dst, budget);
        }
        moved
    }
}

fn move_fluid(src: &mut Tank, dst: &mut Tank, budget: u32) -> u32 {
    let Some((fluid, have)) = src.contents() else {
        return 0;
    };
    let room = match dst.contents() {
        Some((f, _)) if f != fluid => return 0,
        _ => dst.space(),
    };
    let n = budget.min(have).min(room);
    let Some((f, ml)) = src.drain(n) else {
        return 0;
    };
    let put = dst.fill(f, ml).unwrap_or(0);
    debug_assert_eq!(put, ml, "room was checked first");
    put
}

/// How the meter cover decides how many items to move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeterMode {
    /// Move until the target holds `n`.
    TopUp(u32),
    /// Move exactly `n` each action, or nothing when that is not possible.
    Exact(u32),
    /// Move everything above `n` out of the source.
    Keep(u32),
}

impl MeterMode {
    /// The mode's number, at most [`METER_MAX`].
    pub fn valid(self) -> bool {
        match self {
            MeterMode::Keep(n) => n <= METER_MAX,
            MeterMode::TopUp(n) | MeterMode::Exact(n) => (1..=METER_MAX).contains(&n),
        }
    }

    /// Items one action moves, given what the source and target hold and the
    /// target's free room. Never more than [`METER_MAX`], never more than
    /// the source has or the target can take.
    pub fn plan(self, source_have: u32, target_have: u32, target_room: u32) -> u32 {
        let want = match self {
            MeterMode::TopUp(n) => n.saturating_sub(target_have),
            MeterMode::Exact(n) => {
                if source_have >= n && target_room >= n {
                    n
                } else {
                    0
                }
            }
            MeterMode::Keep(n) => source_have.saturating_sub(n),
        };
        want.min(METER_MAX).min(source_have).min(target_room)
    }
}

/// What a signal cover reads from the device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalReading {
    /// Stock, progress or any measure: `value` out of `max`.
    Scaled { value: u32, max: u32 },
    /// A yes/no status: 0 or 15.
    Flag(bool),
}

impl SignalReading {
    /// Strength 0 to 15. Scaled readings round down; an empty or zero-max
    /// reading is 0 and a full one is 15.
    pub fn strength(self) -> u8 {
        match self {
            SignalReading::Flag(on) => u8::from(on) * SIGNAL_MAX,
            SignalReading::Scaled { value, max } => {
                if max == 0 {
                    return 0;
                }
                let v = u64::from(value.min(max)) * u64::from(SIGNAL_MAX) / u64::from(max);
                v as u8
            }
        }
    }
}

/// Settings of a cover, as copied between covers of the same kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoverSettings {
    /// Push cover direction and whitelist.
    Push(Direction, Vec<ItemId>),
    /// Pump cover direction and the fluid it is meant for.
    Pump(Direction, Option<FluidId>),
    /// Meter cover mode.
    Meter(MeterMode),
}

/// The settings copier: copies one cover's settings, pastes onto covers of
/// the same kind. Tier is hardware and is never copied.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConfigCopier {
    held: Option<CoverSettings>,
}

impl ConfigCopier {
    /// Remembers `settings`, replacing what was held.
    pub fn copy(&mut self, settings: CoverSettings) {
        self.held = Some(settings);
    }

    /// Pastes onto a cover whose current settings are `target`. Returns the
    /// new settings, or `None` when nothing is held or the kind differs.
    pub fn paste(&self, target: &CoverSettings) -> Option<CoverSettings> {
        let held = self.held.as_ref()?;
        let same = std::mem::discriminant(held) == std::mem::discriminant(target);
        same.then(|| held.clone())
    }
}
