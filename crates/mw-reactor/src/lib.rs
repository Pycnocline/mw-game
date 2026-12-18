//! Deterministic board-game power rules. No grid, clock or world I/O.
#![forbid(unsafe_code)]

mod codec;
pub mod enriched;
pub mod fission;
pub mod fusion;

pub use codec::DecodeError;
pub type Units = u64;
pub type MilliUnits = u64;

fn bounded(x: u128) -> u64 {
    u64::try_from(x).unwrap_or(u64::MAX)
}
