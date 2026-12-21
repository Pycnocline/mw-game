//! 聚变环与等离子涡轮（暂定布局）。
//!
//! **聚变环**：三层的方环，`x∈[-3,3]`、`z∈[0,6]` 的外圈每层 24 格。中层 `y=0` 是等离子管：控制器占前面中心
//! `(0,0,0)`，其余 23 格是环体段 `base:fusion_ring_segment_t5..t7`（三档可以混用，环的档位取控制器）；上下两层
//! `y=±1` 是通用外壳 `base:shell_t1..t7` 夹出的托架与盖板，共 48 格，所以从侧面看是两层暗色外壳夹着发光的
//! 线圈。环心不是蓝图格。
//! 口位置（壳格兼作口位，不放口方块就仍是环体段）：
//! - 左右两边中心 `(±3,0,3)`：聚变料入口 `base:fusion_fuel_port_t5`，一个进甲料一个进乙料；
//! - 后面中心 `(0,0,6)`：等离子出口 `base:fusion_plasma_port_t5`；
//! - 控制器两侧 `(±1,0,0)`：能量口，环从这里取启动与维持用电。
//!
//! **等离子涡轮**：3×3×3 的机体，控制器在前面中心，其余表面是通用外壳。
//! - 上面中心 `(0,1,1)`：等离子入口，放一档流体入口 `base:port_fluid_in_t1`；
//! - 下面中心 `(0,-1,1)`：冷却等离子出口 `base:fusion_plasma_port_t5`；
//! - 左右面中心 `(±1,0,1)`：两个能量口，每个按五档额定功率上限输出。

use super::plan::{surface, tiers, Plan};
use super::{ENERGY_PORT_PREFIX, FLUID_IN_BLOCK, SHELL_PREFIX};

/// 聚变环蓝图编号。
pub const FUSION_ID: &str = "base:fusion_ring";
/// 等离子涡轮蓝图编号。
pub const PLASMA_ID: &str = "base:plasma_turbine";
const PLASMA_CONTROLLER: &str = "base:plasma_turbine_controller_t5";
/// 聚变料入口方块。
pub const FUEL_PORT_BLOCK: &str = "base:fusion_fuel_port_t5";
/// 等离子口方块：环上是出口，涡轮上是冷却等离子出口。
pub const PLASMA_PORT_BLOCK: &str = "base:fusion_plasma_port_t5";

fn controllers() -> Vec<String> {
    (5..=7)
        .map(|t| format!("base:fusion_ring_controller_t{t}"))
        .collect()
}

/// 环上放约束磁体的格子（中层四角）相对控制器的位置。
pub const FUSION_MAGNET_CELLS: [[i32; 3]; 4] = [[-3, 0, 0], [3, 0, 0], [-3, 0, 6], [3, 0, 6]];

/// 各能级约束磁体的方块名。
pub fn fusion_magnet_blocks() -> Vec<String> {
    (5..=7)
        .map(|t| format!("base:fusion_magnet_t{t}"))
        .collect()
}

/// 等离子涡轮外壳方块：涡轮的外壳格可以换成它。
pub const TURBINE_CASING_BLOCK: &str = "base:plasma_turbine_casing_t5";

fn segments() -> Vec<String> {
    (5..=7)
        .map(|t| format!("base:fusion_ring_segment_t{t}"))
        .collect()
}

pub(super) fn ring_block_names() -> Vec<String> {
    let mut out = controllers();
    out.extend(segments());
    out.extend(fusion_magnet_blocks());
    out.extend([FUEL_PORT_BLOCK, PLASMA_PORT_BLOCK].map(str::to_owned));
    out.extend(tiers(ENERGY_PORT_PREFIX));
    out.extend(tiers(SHELL_PREFIX));
    out
}

pub(super) fn plasma_block_names() -> Vec<String> {
    let mut out = vec![
        PLASMA_CONTROLLER.to_owned(),
        TURBINE_CASING_BLOCK.to_owned(),
    ];
    out.extend([FUEL_PORT_BLOCK, PLASMA_PORT_BLOCK, FLUID_IN_BLOCK].map(str::to_owned));
    out.extend(tiers(SHELL_PREFIX));
    out.extend(tiers(ENERGY_PORT_PREFIX));
    out
}

/// 聚变环蓝图 JSON。
pub fn fusion_blueprint_json() -> String {
    let seg = segments();
    let power = tiers(ENERGY_PORT_PREFIX);
    let fuel = [FUEL_PORT_BLOCK.to_owned()];
    let mut plan = Plan::new(FUSION_ID, &controllers());
    plan.port([-3, 0, 3], &fuel, &seg, "fluid_in", false);
    plan.port([3, 0, 3], &fuel, &seg, "fluid_in", false);
    plan.port(
        [0, 0, 6],
        &[PLASMA_PORT_BLOCK.to_owned()],
        &seg,
        "fluid_out",
        false,
    );
    plan.port([-1, 0, 0], &power, &seg, "power", false);
    plan.port([1, 0, 0], &power, &seg, "power", false);
    let casing = tiers(SHELL_PREFIX);
    for at in surface([-3, -1, 0], [3, 1, 6]) {
        let [x, y, z] = at;
        let ring = x.abs() == 3 || z == 0 || z == 6;
        if !ring || plan.taken(at) {
            continue;
        }
        if y == 0 {
            if FUSION_MAGNET_CELLS.contains(&at) {
                plan.shell(at, &fusion_magnet_blocks());
            } else if at != [0, 0, 0] {
                plan.shell(at, &seg);
            }
        } else {
            plan.wall(at, &casing);
        }
    }
    plan.json()
}

/// 等离子涡轮蓝图 JSON。
pub fn plasma_blueprint_json() -> String {
    let mut shell = tiers(SHELL_PREFIX);
    shell.push(TURBINE_CASING_BLOCK.to_owned());
    let power = tiers(ENERGY_PORT_PREFIX);
    let mut plan = Plan::new(PLASMA_ID, &[PLASMA_CONTROLLER.to_owned()]);
    plan.port(
        [0, 1, 1],
        &[FLUID_IN_BLOCK.to_owned()],
        &shell,
        "fluid_in",
        false,
    );
    plan.port(
        [0, -1, 1],
        &[PLASMA_PORT_BLOCK.to_owned()],
        &shell,
        "fluid_out",
        false,
    );
    plan.port([-1, 0, 1], &power, &shell, "power", false);
    plan.port([1, 0, 1], &power, &shell, "power", false);
    for at in surface([-1, -1, 0], [1, 1, 2]) {
        if at != [0, 0, 0] && !plan.taken(at) {
            plan.wall(at, &shell);
        }
    }
    plan.json()
}
