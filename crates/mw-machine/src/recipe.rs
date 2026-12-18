use mw_power::Power;

pub type ItemId = u32;
pub use mw_logistics::FluidId;

/// Fluids a batch takes and gives, in millilitres. The i-th input is drawn from the
/// machine's i-th input tank, the i-th output goes to its i-th output tank.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FluidIo {
    pub inputs: Vec<(FluidId, u32)>,
    pub outputs: Vec<(FluidId, u32)>,
    /// The outputs come out of the ground: each batch asks the machine's
    /// [`crate::SourceGate`] how much is really there.
    pub source: bool,
}

/// One selectable speed. The player picks a mode; it affects new batches only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mode {
    pub duration_ms: u64,
    /// Units per second while the batch runs.
    pub power: Power,
}

/// One batch turns `inputs` into `outputs`. Mode 0 is the normal speed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recipe {
    pub id: u32,
    /// Lowest supply tier at which the recipe runs, also the lowest machine tier.
    pub min_tier: u8,
    pub inputs: Vec<(ItemId, u32)>,
    pub outputs: Vec<(ItemId, u32)>,
    pub fluids: FluidIo,
    pub modes: Vec<Mode>,
}

impl Recipe {
    pub fn is_valid(&self) -> bool {
        !self.modes.is_empty() && self.modes.iter().all(|m| m.duration_ms > 0)
    }
}
