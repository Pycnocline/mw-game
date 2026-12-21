//! Later-phase chemistry rules of the industry core (group
//! `industry-chemistry-later`): the mixer's declared-ratio blends, the air
//! separator's ports-full stop and the still's water yield.
//!
//! Integer only and clock-free: a run is a count of batches, never a duration.
//! Blend ratios, air yields, run times and power are not in the design yet and
//! are passed in by the caller; see the shard README.

/// Water, in millilitres, one still batch takes.
pub const STILL_BATCH_ML: u64 = 1_000;
/// Distilled water, in millilitres, one still batch gives.
pub const STILL_YIELD_ML: u64 = 900;

/// The two machines of this group that come in tiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChemMachine {
    /// Blends powders and liquids into slurry or solution.
    Mixer,
    /// Takes ambient air and gives nitrogen and oxygen.
    AirSeparator,
}

impl ChemMachine {
    /// Lowest and highest tier the machine comes in (t2 to t4 for both).
    pub fn tiers(self) -> (u8, u8) {
        (2, 4)
    }

    /// Block id at `tier`, or `None` outside the tier range.
    pub fn block_id(self, tier: u8) -> Option<String> {
        let (lo, hi) = self.tiers();
        if !(lo..=hi).contains(&tier) {
            return None;
        }
        let name = match self {
            Self::Mixer => "mixer",
            Self::AirSeparator => "air_separator",
        };
        Some(format!("base:{name}_t{tier}"))
    }
}

/// Why a blend could not be declared or run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlendError {
    /// A blend needs at least two parts, each with a nonzero amount.
    BadRatio,
    /// The stock holds less than one batch of this part.
    Short(String),
}

/// A declared blend: the amount of each part that makes one batch of slurry or
/// solution. Amounts are in the unit of the stock (micro-shares or millilitres).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blend {
    parts: Vec<(String, u64)>,
}

/// What a mixer made, and exactly what went in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mixture {
    /// The declared blend.
    pub blend: Blend,
    /// Batches made.
    pub batches: u64,
}

impl Blend {
    /// Declares a blend; at least two distinct parts, every amount above zero.
    pub fn new(parts: &[(&str, u64)]) -> Result<Self, BlendError> {
        let distinct = parts
            .iter()
            .enumerate()
            .all(|(i, p)| parts[..i].iter().all(|q| q.0 != p.0));
        if parts.len() < 2 || !distinct || parts.iter().any(|p| p.1 == 0) {
            return Err(BlendError::BadRatio);
        }
        Ok(Self {
            parts: parts.iter().map(|p| (p.0.to_owned(), p.1)).collect(),
        })
    }

    /// The declared parts of one batch.
    pub fn parts(&self) -> &[(String, u64)] {
        &self.parts
    }

    /// Total amount of one batch; the mixer loses none of it.
    pub fn batch_total(&self) -> u64 {
        self.parts.iter().map(|p| p.1).sum()
    }

    /// Blends as many whole batches as `stock` allows, at most `limit`, and takes
    /// the parts out of `stock`. On failure the stock is unchanged.
    pub fn mix(&self, stock: &mut [(String, u64)], limit: u64) -> Result<Mixture, BlendError> {
        let mut batches = limit;
        for (id, per) in &self.parts {
            let held = stock.iter().find(|s| &s.0 == id).map_or(0, |s| s.1);
            if held < *per {
                return Err(BlendError::Short(id.clone()));
            }
            batches = batches.min(held / per);
        }
        for (id, per) in &self.parts {
            let slot = stock.iter_mut().find(|s| &s.0 == id).expect("checked");
            slot.1 -= per * batches;
        }
        Ok(Mixture {
            blend: self.clone(),
            batches,
        })
    }
}

impl Mixture {
    /// Total amount held; equals what was taken from the stock.
    pub fn total(&self) -> u64 {
        self.blend.batch_total() * self.batches
    }

    /// What a separator gets back from it: every part, in full, in declared order.
    pub fn unmix(&self) -> Vec<(String, u64)> {
        self.blend
            .parts
            .iter()
            .map(|p| (p.0.clone(), p.1 * self.batches))
            .collect()
    }
}

/// What the air separator gives per batch, in millilitres.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AirYield {
    /// Nitrogen per batch.
    pub nitrogen_ml: u64,
    /// Oxygen per batch.
    pub oxygen_ml: u64,
}

/// Batches the air separator can run: air is free and needs no input pipe, so
/// only the two output ports limit it. A port that cannot take a whole batch
/// stops the machine; nothing is split or dropped.
pub fn air_batches(y: AirYield, nitrogen_room: u64, oxygen_room: u64, want: u64) -> u64 {
    let by_room = |room: u64, per: u64| room.checked_div(per).unwrap_or(u64::MAX);
    want.min(by_room(nitrogen_room, y.nitrogen_ml))
        .min(by_room(oxygen_room, y.oxygen_ml))
}

/// Result of running the still on a volume of water.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Distillation {
    /// Whole batches run.
    pub batches: u64,
    /// Distilled water made.
    pub water_ml: u64,
    /// Evaporated, kept as its own loss line.
    pub evaporated_ml: u64,
    /// Water not enough for another batch; stays in the tank.
    pub left_ml: u64,
}

/// Runs the still on `water_ml`: each whole 1,000 ml gives 900 ml and evaporates
/// the other 100; a remainder under 1,000 ml stays.
pub fn distill(water_ml: u64) -> Distillation {
    let batches = water_ml / STILL_BATCH_ML;
    Distillation {
        batches,
        water_ml: batches * STILL_YIELD_ML,
        evaporated_ml: batches * (STILL_BATCH_ML - STILL_YIELD_ML),
        left_ml: water_ml % STILL_BATCH_ML,
    }
}
