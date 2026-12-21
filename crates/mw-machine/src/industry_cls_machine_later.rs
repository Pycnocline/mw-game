//! Later-phase machine rules of the industry core (group
//! `industry-cls-machine-later`): alloyer, melter, caster, electrolyzer,
//! recycler, oil pump rig and water pump.
//!
//! Amounts of material are in quarter-shares (see `industry_materials_1`), so
//! every rule is integer and loses nothing it does not declare. Clock-free: a
//! run is a count of batches. Rates, power and the declared conversions the
//! design leaves open are arguments, not constants; see the shard README.

use crate::industry_materials_1::Form;

/// The seven machines of this group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClsMachine {
    /// Mixes two or three powders or ingots into an alloy.
    Alloyer,
    /// Melts any meltable form into molten fluid of the same amount.
    Melter,
    /// Casts molten fluid into ingot, plate, rod, gear or tube.
    Caster,
    /// Splits water into hydrogen and oxygen.
    Electrolyzer,
    /// Takes parts and finished goods apart into powder and fines.
    Recycler,
    /// Pumps crude oil from an oil-field block.
    PumpRig,
    /// Pumps water from a source block.
    WaterPump,
}

impl ClsMachine {
    /// All seven machines.
    pub const ALL: [ClsMachine; 7] = [
        Self::Alloyer,
        Self::Melter,
        Self::Caster,
        Self::Electrolyzer,
        Self::Recycler,
        Self::PumpRig,
        Self::WaterPump,
    ];

    /// Lowest and highest tier the machine comes in.
    pub fn tiers(self) -> (u8, u8) {
        match self {
            Self::Alloyer => (1, 5),
            Self::Melter | Self::Caster | Self::Recycler => (2, 5),
            Self::Electrolyzer | Self::WaterPump => (1, 4),
            Self::PumpRig => (1, 3),
        }
    }

    /// Block id at `tier`, or `None` outside the tier range.
    pub fn block_id(self, tier: u8) -> Option<String> {
        let (lo, hi) = self.tiers();
        let name = match self {
            Self::Alloyer => "alloyer",
            Self::Melter => "melter",
            Self::Caster => "caster",
            Self::Electrolyzer => "electrolyzer",
            Self::Recycler => "recycler",
            Self::PumpRig => "pump_rig",
            Self::WaterPump => "water_pump",
        };
        (lo..=hi)
            .contains(&tier)
            .then(|| format!("base:{name}_t{tier}"))
    }
}

/// Alloys as many whole batches as `stock` allows. `ratio` is the quarter-shares
/// of each part in one batch (two or three parts); what goes in comes out as
/// alloy quarter-shares, none lost. Returns `(batches, quarters made)` and takes
/// the parts out of `stock`; `None` and no change when the ratio is not 2 or 3
/// nonzero distinct parts or any part is short for one batch.
pub fn alloy(stock: &mut [(String, u64)], ratio: &[(&str, u64)]) -> Option<(u64, u64)> {
    let distinct = ratio
        .iter()
        .enumerate()
        .all(|(i, p)| ratio[..i].iter().all(|q| q.0 != p.0));
    if !(2..=3).contains(&ratio.len()) || !distinct || ratio.iter().any(|p| p.1 == 0) {
        return None;
    }
    let mut batches = u64::MAX;
    for (id, per) in ratio {
        let held = stock.iter().find(|s| s.0 == *id).map_or(0, |s| s.1);
        batches = batches.min(held / per);
    }
    if batches == 0 {
        return None;
    }
    for (id, per) in ratio {
        stock.iter_mut().find(|s| s.0 == *id)?.1 -= per * batches;
    }
    let total: u64 = ratio.iter().map(|p| p.1).sum();
    Some((batches, total * batches))
}

/// Melts `count` pieces of `form`: molten fluid in quarter-shares, the same
/// amount. Fines and powder melt too; nothing here is unmeltable.
pub fn melt(form: Form, count: u64) -> u64 {
    u64::from(form.quarters()) * count
}

/// Whether the caster can cast `form`.
pub fn castable(form: Form) -> bool {
    matches!(
        form,
        Form::Ingot | Form::Plate | Form::Rod | Form::Gear | Form::Tube
    )
}

/// Casts molten fluid into `form`: `(pieces, quarters left in the tank)`.
/// `None` when the form cannot be cast. The leftover is not lost; it stays.
pub fn cast(molten_quarters: u64, form: Form) -> Option<(u64, u64)> {
    castable(form).then(|| {
        let q = u64::from(form.quarters());
        (molten_quarters / q, molten_quarters % q)
    })
}

/// A declared electrolysis: what `water_ml` of water splits into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Split {
    /// Water taken per batch.
    pub water_ml: u64,
    /// Hydrogen made per batch.
    pub hydrogen_ml: u64,
    /// Oxygen made per batch.
    pub oxygen_ml: u64,
}

/// Runs `want` batches of `split` on `water_ml` of water, limited by the water
/// and by the room in both gas ports. Returns the batches run; a port that
/// cannot take a whole batch stops the machine.
pub fn electrolyze(split: Split, water_ml: u64, h_room: u64, o_room: u64, want: u64) -> u64 {
    let by = |have: u64, per: u64| have.checked_div(per).unwrap_or(u64::MAX);
    want.min(by(water_ml, split.water_ml))
        .min(by(h_room, split.hydrogen_ml))
        .min(by(o_room, split.oxygen_ml))
}

/// One material of a part being recycled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    /// Material id.
    pub material: String,
    /// Quarter-shares of it in the recipe of the part.
    pub quarters: u64,
    /// Quarter-shares the declared dismantling loss takes.
    pub loss: u64,
}

/// What the recycler returns for one material.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refund {
    /// Material id.
    pub material: String,
    /// Powder returned.
    pub powder: u64,
    /// Fines returned.
    pub fines: u64,
    /// Quarter-shares lost in dismantling, listed on a line of its own.
    pub lost: u64,
}

/// Dismantles one part: each material returns its recipe quarters minus the
/// declared loss, as powder (4 quarters) and fines (the rest). `None` if a loss
/// is larger than the material it comes from.
pub fn recycle(part: &[Piece]) -> Option<Vec<Refund>> {
    part.iter()
        .map(|p| {
            let back = p.quarters.checked_sub(p.loss)?;
            Some(Refund {
                material: p.material.clone(),
                powder: back / 4,
                fines: back % 4,
                lost: p.loss,
            })
        })
        .collect()
}

/// An oil pump rig on its field: it pulls the field's fixed sequence, one entry
/// per batch, and starts over at the end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PumpCursor {
    next: usize,
}

impl PumpCursor {
    /// Pulls the next batch of crude oil, in millilitres, from `sequence`. The
    /// rig works only on an oil-field block; off the field, or on an empty
    /// sequence, it returns 0 and does not advance.
    pub fn pull(&mut self, on_field: bool, sequence: &[u64]) -> u64 {
        if !on_field || sequence.is_empty() {
            return 0;
        }
        let ml = sequence[self.next % sequence.len()];
        self.next = (self.next + 1) % sequence.len();
        ml
    }
}

/// Water a pump takes in one batch: it works only beside a source block, and
/// never more than the tank has room for.
pub fn pump_water(has_source: bool, per_batch_ml: u64, room_ml: u64) -> u64 {
    if has_source {
        per_batch_ml.min(room_ml)
    } else {
        0
    }
}
