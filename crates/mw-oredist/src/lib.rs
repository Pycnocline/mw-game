//! 区域资源表、空间分布与采掘产量。只描述新世界预设，旧世界仍由原生成器恢复。
#![forbid(unsafe_code)]
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

pub mod bulk_drill;
mod clumps;
mod deposits;
pub mod extractor;
mod fields;
pub mod names;
pub mod orbit;
pub mod orbital;
mod query;
pub mod rig;
mod scatter;
mod table;
mod validation;
pub mod world_excavation_rig;
pub mod world_mobile_stations;
pub mod world_mobile_stations_later;
pub mod world_orbital_mining;
pub mod world_orbital_mining_later;
pub mod world_ore;
pub mod world_remote_extractor;
mod wrr;

pub use clumps::*;
pub use deposits::RegionDeposits;
pub use fields::{permilles, vent_allowed, RegionFields};
pub use query::*;
pub use scatter::*;
pub use table::*;
pub use validation::validate_tables;
pub use wrr::wrr_sequence;
