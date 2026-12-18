//! A fixed five-by-five board. Each adjacent cell shares an edge.
mod layout;
mod preview;
mod save;
mod state;
pub use layout::*;
pub use preview::*;
pub use state::*;

pub const ROWS: usize = 5;
pub const COLS: usize = 5;
pub const SHELL_CAPACITY_MHEAT: i64 = 9_600_000;
pub const ROD_LIFE_HALF_MS: u64 = 14_400_000;

const HIGH: i64 = 4_800_000 * 24;
const LOW: i64 = 3_840_000 * 24;
const STOP: i64 = 7_680_000 * 24;
const START: i64 = 1_920_000 * 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Full,
    Derated,
    Stopped,
}

impl Mode {
    fn factor(self) -> u64 {
        match self {
            Self::Full => 2,
            Self::Derated => 1,
            Self::Stopped => 0,
        }
    }
}
