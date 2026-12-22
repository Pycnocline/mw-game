//! 工程单位：任务规划与飞行机调度。
#![deny(missing_docs)]

mod crew;
mod plan;

pub use crew::{Crew, Haul, Outcome, Site, Stall, DRONES};
pub use plan::{plan, Job, Task, MAX_LAYERS, MAX_TASKS};

/// 工程仓的方块名。
pub const DEPOT_BLOCK: &str = "base:work_depot";
