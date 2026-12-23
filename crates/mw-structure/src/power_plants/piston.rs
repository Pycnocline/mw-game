//! 小型蒸汽机（暂定布局）：控制器、背后的进汽口、右侧的能量口，三格。
//!
//! 进汽口是通用流体入口 `base:port_fluid_in_t*`，能量口 `base:port_energy_t*`。控制器分零、一、二档。

use super::plan::{tiers, Plan};
use super::{ENERGY_PORT_PREFIX, FLUID_IN_PREFIX};

/// 蓝图编号。
pub const PISTON_ID: &str = "base:steam_engine";
/// 三档控制器方块。
pub const PISTON_CONTROLLERS: [&str; 3] = [
    "base:steam_engine_t0",
    "base:steam_engine_t1",
    "base:steam_engine_t2",
];

pub(super) fn block_names() -> Vec<String> {
    let mut out = PISTON_CONTROLLERS.map(str::to_owned).to_vec();
    out.extend(tiers(FLUID_IN_PREFIX));
    out.extend(tiers(ENERGY_PORT_PREFIX));
    out
}

/// 小型蒸汽机蓝图 JSON。
pub fn piston_blueprint_json() -> String {
    let mut plan = Plan::new(PISTON_ID, &PISTON_CONTROLLERS.map(str::to_owned));
    plan.port([0, 0, 1], &tiers(FLUID_IN_PREFIX), &[], "fluid_in", false);
    plan.port([1, 0, 0], &tiers(ENERGY_PORT_PREFIX), &[], "power", false);
    plan.json()
}
