//! 池式大堆芯（暂定布局）：一口圆形竖井，池沿露出地面一格，池底立着燃料格架。
//!
//! 控制器在池沿正前方，池中心在 `(0, ·, 9)`。下面的偏移都相对池中心，`y` 相对控制器：
//! - 池壁：一圈离中心 9 格左右的外壳，`y` 从 −13 到 0；池底 `y = −14` 是一整片圆盘；
//! - 格架：`y` 从 −13 到 −11 共三层，每层是 9×9 去掉四角各三格、再去掉中间十字五格，正好 64 格，
//!   对应一盘 64 件燃料组件；
//! - 控制棒导柱：格架中间的十字，三层都是堆壳；
//! - 池沿上的口（壳格兼作口位）：左侧四个蒸汽口、右侧四个进水口，都隔一格一个，管道互不相碰；
//!   后侧一个物料入口装新燃料，一个出料口出乏燃料。
//!
//! 池里灌不灌水不影响成形，格架上方十一格深的空间留给水。

use super::parts;
use super::plan::{tiers, Plan};
use super::{ITEM_IN_BLOCK, ITEM_OUT_BLOCK, SHELL_PREFIX, STEAM_PORT_BLOCK};

/// 蓝图编号。
pub const POOL_ID: &str = "base:pool_core";
const CONTROLLER: &str = "base:pool_core_controller_t6";
/// 燃料格架方块，运转时发蓝光。
pub const POOL_GRID_BLOCK: &str = "base:pool_core_grid_t6";
const CASING: &str = "base:fission_core_casing_t3";
/// 各档通用流体入口的方块名前缀，加 `_t1` 至 `_t7`。
pub const FLUID_IN_PREFIX: &str = "base:port_fluid_in";

/// 池中心在控制器后面几格。
pub(super) const CENTRE_Z: i32 = 9;
/// 池底圆盘的高度。
pub(super) const FLOOR_Y: i32 = -14;
/// 格架的层。
const GRID_Y: std::ops::RangeInclusive<i32> = -13..=-11;
/// 池水截面：离中心的距离平方不超过它。
pub(super) const WATER_R2: i32 = 74;
/// 池壁外沿：离中心的距离平方不超过它。
pub(super) const WALL_R2: i32 = 92;
/// 池沿两侧四个口在前后方向上的位置。
const SIDE_PORTS: [i32; 4] = [-3, -1, 1, 3];

pub(super) fn block_names() -> Vec<String> {
    let mut out: Vec<String> = [
        CONTROLLER,
        POOL_GRID_BLOCK,
        CASING,
        STEAM_PORT_BLOCK,
        ITEM_IN_BLOCK,
        ITEM_OUT_BLOCK,
    ]
    .map(str::to_owned)
    .into();
    out.extend(tiers(SHELL_PREFIX));
    out.extend(parts::blocks_of(POOL_ID));
    out.extend(tiers(FLUID_IN_PREFIX));
    out
}

/// 格架一层里的一格是什么：燃料格架、中间的导柱，或者不属于格架。
fn grid_cell(x: i32, z: i32) -> Option<bool> {
    let (x, z) = (x.abs(), z.abs());
    if x + z <= 1 {
        return Some(false);
    }
    (x <= 4 && z <= 4 && x + z <= 6).then_some(true)
}

/// 池式大堆芯蓝图 JSON。
pub fn pool_blueprint_json() -> String {
    let mut shell = tiers(SHELL_PREFIX);
    shell.push(CASING.to_owned());
    let casing = [CASING.to_owned()];
    let grid = [POOL_GRID_BLOCK.to_owned()];
    let water_in = tiers(FLUID_IN_PREFIX);
    let steam = [STEAM_PORT_BLOCK.to_owned()];
    let at = |x: i32, y: i32, z: i32| [x, y, z + CENTRE_Z];
    let mut plan = Plan::new(POOL_ID, &[CONTROLLER.to_owned()]);
    for z in SIDE_PORTS {
        plan.port(at(-9, 0, z), &steam, &shell, "fluid_out", false);
        plan.port(at(9, 0, z), &water_in, &shell, "fluid_in", false);
    }
    parts::place(&mut plan, POOL_ID, &shell);
    let fresh = [ITEM_IN_BLOCK.to_owned()];
    let spent = [ITEM_OUT_BLOCK.to_owned()];
    plan.port(at(-2, 0, 9), &fresh, &shell, "item_in", false);
    plan.port(at(2, 0, 9), &spent, &shell, "item_out", false);
    for x in -9..=9 {
        for z in -9..=9 {
            let r2 = x * x + z * z;
            if r2 > WALL_R2 {
                continue;
            }
            plan.wall(at(x, FLOOR_Y, z), &shell);
            if r2 > WATER_R2 {
                for y in FLOOR_Y + 1..=0 {
                    let cell = at(x, y, z);
                    if cell != [0, 0, 0] && !plan.taken(cell) {
                        plan.wall(cell, &shell);
                    }
                }
            }
            if let Some(fuel) = grid_cell(x, z) {
                for y in GRID_Y {
                    plan.shell(at(x, y, z), if fuel { &grid } else { &casing });
                }
            }
        }
    }
    plan.json()
}
