//! Integer generation, fluid budgets and daylight integrals for the game.
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556
pub mod boiler;
mod codec;
pub mod fuel;
pub mod generator;
pub mod geothermal;
pub mod incinerator;
pub mod power_fuel_generators;
pub mod power_kinetic_renewables;
pub mod power_large_turbines;
pub mod power_steam_boilers;
pub mod power_steam_boilers_later;
pub mod rotor;
pub mod solar;
pub mod turbine;
pub mod water;
pub mod weather;
pub mod wind;
pub use boiler::*;
pub use codec::DecodeError;
pub use fuel::*;
pub use generator::*;
pub use geothermal::*;
pub use incinerator::*;
pub use rotor::*;
pub use solar::*;
pub use turbine::*;
pub use water::*;
pub use weather::*;
pub use wind::*;

pub type Ml = u64;
pub type Mu = u64;
pub type Units = u64;
pub type Cu = u64;

fn bounded(n: u128) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}
