//! Boards and surface-mount parts: which carrier and which part a generation of
//! control board uses.

/// Surface-mount parts one batch makes.
pub const SMD_PER_BATCH: u64 = 8;

/// What carries a control board's parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carrier {
    /// Plastic plate and copper wire pressed together (generation 1).
    Substrate,
    /// A substrate etched with acid into traces (generation 2 on).
    EtchedBoard,
}

impl Carrier {
    /// Item id.
    pub fn id(self) -> &'static str {
        match self {
            Self::Substrate => "base:substrate",
            Self::EtchedBoard => "base:etched_board",
        }
    }

    /// The carrier of `generation` (from 1): substrate first, etched board from 2.
    pub fn of(generation: u8) -> Self {
        if generation >= 2 {
            Self::EtchedBoard
        } else {
            Self::Substrate
        }
    }
}

/// Which small part a board takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Surface-mount part, 8 to a batch.
    Smd,
    /// Discrete component; old recipes keep working.
    Discrete,
}

/// The part for `generation`: from generation 2 the surface-mount part replaces
/// the discrete one when there is stock of it; otherwise (and always in
/// generation 1) the discrete component is used.
pub fn part_for(generation: u8, smd_in_stock: bool) -> Part {
    if generation >= 2 && smd_in_stock {
        Part::Smd
    } else {
        Part::Discrete
    }
}

/// Surface-mount parts made by `batches` batches.
pub fn smd_made(batches: u64) -> u64 {
    batches * SMD_PER_BATCH
}

/// Etched boards from `substrates` and `acid_ml` when each board takes
/// `acid_per_board` of acid (the design gives no amount, so the caller does).
pub fn etched_boards(substrates: u64, acid_ml: u64, acid_per_board: u64) -> u64 {
    substrates.min(acid_ml.checked_div(acid_per_board).unwrap_or(u64::MAX))
}
