//! 工程单位：任务规划、飞行机与地面工程车调度。
#![deny(missing_docs)]

mod crew;
mod ground;
mod plan;
mod site;

pub use crew::{Crew, DRONES};
pub use ground::TRUCKS;
pub use plan::{plan, Job, Task, MAX_LAYERS, MAX_TASKS};
pub use site::{Haul, Outcome, Site, Stall};

/// 工程仓的方块名。
pub const DEPOT_BLOCK: &str = "base:work_depot";
