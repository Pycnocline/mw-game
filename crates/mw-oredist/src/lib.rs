//! 区域资源表、空间分布与采掘产量。只描述新世界预设，旧世界仍由原生成器恢复。
#![forbid(unsafe_code)]

mod clumps;
mod deposits;
pub mod extractor;
mod fields;
pub mod names;
pub mod orbital;
pub mod rig;
mod scatter;
mod table;
mod validation;
mod wrr;

pub use clumps::*;
pub use deposits::RegionDeposits;
pub use fields::{permilles, vent_allowed, RegionFields};
pub use scatter::*;
pub use table::*;
pub use validation::validate_tables;
pub use wrr::wrr_sequence;
