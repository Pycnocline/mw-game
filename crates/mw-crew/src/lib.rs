//! 工程单位：任务规划、飞行机与地面工程车调度。
#![deny(missing_docs)]

mod crew;
mod ground;
mod hold;
mod order;
mod plan;
mod site;
mod site_rules;
mod unit;

pub use crew::{Crew, DRONES};
pub use ground::TRUCKS;
pub use hold::{depot_cells, pick_held, MAX_HELD};
pub use order::Order;
pub use plan::{plan, Job, Task, MAX_LAYERS, MAX_TASKS};
pub use site::{Haul, Outcome, Site, Stall};
pub use site_rules::{nearest_depot, survey_top, DEPOT_REACH, SURVEY_DEPTH};
pub use unit::{is_working, working_mark, DRONE_KIND, TRUCK_KIND};

/// 工程仓的方块名。
pub const DEPOT_BLOCK: &str = "base:work_depot";
