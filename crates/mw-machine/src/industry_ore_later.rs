//! Later-phase ore rules of the industry core (group `industry-ore-later`): the
//! centrifuge's lossless separation and the grinding ball's wear.
//!
//! Integer only and clock-free: a run is a count of batches. Separation ratios,
//! ball presses and ore yields beyond the shard README are not in the design
//! yet and are passed in by the caller.

/// Batches one grinding ball lasts.
pub const BATCHES_PER_BALL: u32 = 40;
/// Balls one steel plate presses into (a proposal, not confirmed).
pub const BALLS_PER_PLATE: u64 = 4;

/// Lowest tier of the centrifuge; tier 1 belongs to the biology group.
pub const CENTRIFUGE_MIN_TIER: u8 = 2;
/// Highest tier of the centrifuge.
pub const CENTRIFUGE_MAX_TIER: u8 = 4;

/// Block id of the centrifuge at `tier` (2 to 4), else `None`.
pub fn centrifuge_id(tier: u8) -> Option<String> {
    (CENTRIFUGE_MIN_TIER..=CENTRIFUGE_MAX_TIER)
        .contains(&tier)
        .then(|| format!("base:centrifuge_t{tier}"))
}

/// What a centrifuge pulled out of a mixture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Separation {
    /// Whole batches separated.
    pub batches: u64,
    /// Each component and its amount, in declared order.
    pub parts: Vec<(String, u64)>,
    /// What is not a whole batch; it stays as it was.
    pub left: u64,
}

/// Splits `total` of a mixture into its declared components. `ratio` is the
/// amount of each component in one batch. Every whole batch goes out in full, so
/// parts plus `left` always equal `total`. `None` for fewer than two components
/// or a zero amount.
pub fn separate(total: u64, ratio: &[(&str, u64)]) -> Option<Separation> {
    if ratio.len() < 2 || ratio.iter().any(|p| p.1 == 0) {
        return None;
    }
    let per_batch: u64 = ratio.iter().map(|p| p.1).sum();
    let batches = total / per_batch;
    Some(Separation {
        batches,
        parts: ratio
            .iter()
            .map(|p| (p.0.to_owned(), p.1 * batches))
            .collect(),
        left: total % per_batch,
    })
}

/// The two grinding stages of an ore line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Coarse grinding; uses no ball.
    Coarse,
    /// Fine grinding; wears the balls.
    Fine,
}

/// A fine grinding batch could not start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoBall;

/// The ball charge of a fine grinder: one ball covers 40 batches, taken from the
/// supply port when the first batch of a window starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BallCharge {
    used: u32,
    consumed: u64,
}

impl BallCharge {
    /// Batches left on the ball now in the grinder; 0 when none is loaded.
    pub fn left(&self) -> u32 {
        (BATCHES_PER_BALL - self.used) % BATCHES_PER_BALL
    }

    /// Balls taken so far.
    pub fn consumed(&self) -> u64 {
        self.consumed
    }

    /// Runs one batch of `stage`. Coarse grinding never needs a ball. Fine
    /// grinding takes one from `balls` at the start of a window and stops with
    /// [`NoBall`] when there is none; the charge then stays as it was.
    pub fn run_batch(&mut self, stage: Stage, balls: &mut u64) -> Result<(), NoBall> {
        if stage == Stage::Coarse {
            return Ok(());
        }
        if self.used == 0 {
            *balls = balls.checked_sub(1).ok_or(NoBall)?;
            self.consumed += 1;
        }
        self.used = (self.used + 1) % BATCHES_PER_BALL;
        Ok(())
    }
}

/// Balls pressed from `plates` steel plates.
pub fn balls_from_plates(plates: u64) -> u64 {
    plates * BALLS_PER_PLATE
}
