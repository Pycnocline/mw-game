//! Deterministic board-game power rules. No grid, clock or world I/O.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

pub mod basin;
mod codec;
pub mod dry_store;
pub mod enriched;
pub mod fission;
pub mod fusion;
pub mod pool;
pub mod power_enriched_fuel_reactor;
pub mod power_fission_core;
pub mod power_fission_core_later;
pub mod power_fusion;
pub mod power_fusion_later;
pub mod power_waste_to_power;

pub use codec::DecodeError;
pub type Units = u64;
pub type MilliUnits = u64;

fn bounded(x: u128) -> u64 {
    u64::try_from(x).unwrap_or(u64::MAX)
}
