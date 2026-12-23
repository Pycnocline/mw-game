//! 砖砌锅炉（暂定布局）：宽 3、高 2、深 3 的炉体，控制器在前排下层中间，其余表面是通用外壳。
//!
//! 中间一排下层是三个火箱、上层是三个水箱，都是单独放的部件（见 [`super::PlantPart`]）。
//! 口位置（壳格兼作口位，不放口方块就仍是外壳）：
//! - 后面下层中间 `(0,0,2)`：物料入口，放固体燃料；
//! - 后面上层左侧 `(-1,1,2)`：流体入口，进水；
//! - 后面上层中间 `(0,1,2)`：流体出口，出蒸汽。

use super::plan::{surface, tiers, Plan};
use super::{parts, FLUID_IN_PREFIX, FLUID_OUT_PREFIX, ITEM_IN_BLOCK, SHELL_PREFIX};

/// 蓝图编号。
pub const BRICK_BOILER_ID: &str = "base:brick_boiler";
const CONTROLLER: &str = "base:boiler_brick_controller_t2";

pub(super) fn block_names() -> Vec<String> {
    let mut out = vec![CONTROLLER.to_owned(), ITEM_IN_BLOCK.to_owned()];
    out.extend(tiers(SHELL_PREFIX));
    out.extend(tiers(FLUID_IN_PREFIX));
    out.extend(tiers(FLUID_OUT_PREFIX));
    out.extend(parts::blocks_of(BRICK_BOILER_ID));
    out
}

/// 砖砌锅炉蓝图 JSON。
pub fn brick_boiler_blueprint_json() -> String {
    let shell = tiers(SHELL_PREFIX);
    let mut plan = Plan::new(BRICK_BOILER_ID, &[CONTROLLER.to_owned()]);
    plan.port(
        [0, 0, 2],
        &[ITEM_IN_BLOCK.to_owned()],
        &shell,
        "item_in",
        false,
    );
    plan.port(
        [-1, 1, 2],
        &tiers(FLUID_IN_PREFIX),
        &shell,
        "fluid_in",
        false,
    );
    plan.port(
        [0, 1, 2],
        &tiers(FLUID_OUT_PREFIX),
        &shell,
        "fluid_out",
        false,
    );
    parts::place(&mut plan, BRICK_BOILER_ID, &shell);
    for at in surface([-1, 0, 0], [1, 1, 2]) {
        if at != [0, 0, 0] && !plan.taken(at) {
            plan.wall(at, &shell);
        }
    }
    plan.json()
}
