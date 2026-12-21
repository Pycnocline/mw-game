//! Pure integer storage, transmission capacity and rolling power readouts.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

pub mod array;
pub mod busbar;
pub mod cabinet;
mod codec;
pub mod hydrogen;
pub mod lines;
pub mod meter;
pub mod power_energy_storage;
pub mod power_energy_storage_later;
pub mod power_grid_transmission;
pub mod power_grid_transmission_later;
pub mod power_long_range_transmission;
pub mod power_monitoring_later;
pub mod power_pumped_storage;
pub mod pumped;
pub mod remote;
pub mod switch;
pub mod window;

pub use array::*;
pub use busbar::*;
pub use cabinet::*;
pub use codec::DecodeError;
pub use hydrogen::*;
pub use lines::*;
pub use meter::*;
pub use pumped::*;
pub use remote::*;
pub use switch::*;
pub use window::*;

pub type Mu = u64;
pub type Units = u64;
pub fn rated(tier: u8) -> Units {
    10 * 3u64.pow(u32::from(tier.min(7)))
}
fn bounded(n: u128) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}
