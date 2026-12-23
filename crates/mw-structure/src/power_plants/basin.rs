//! 乏燃料水池（暂定布局）：一口长方形深池，池沿露出地面一格，池底立着两层燃料格架。
//!
//! 控制器在池沿正前方，`y` 相对控制器：
//! - 池壁：外沿 13×11 格，`y` 从 −8 到 0；池底 `y = −9` 是一整片；
//! - 格架：`y = −8` 与 −7 两层，每层四排、每排左右各四格，共 64 格，一格对应一件组件；排与排之间空一格，
//!   站在池沿往下看能看清每一排；
//! - 池沿上的口（壳格兼作口位）：左侧一个物料入口收刚退下来的燃料，右侧一个出料口出凉透的，后侧两个进水口。
//!
//! 池里灌不灌水不影响成形，格架上方六格深的空间留给水。

use super::parts;
use super::plan::{tiers, Plan};
use super::{FLUID_IN_PREFIX, ITEM_IN_BLOCK, ITEM_OUT_BLOCK, POOL_GRID_BLOCK, SHELL_PREFIX};

/// 蓝图编号。
pub const BASIN_ID: &str = "base:fuel_basin";
const CONTROLLER: &str = "base:fuel_basin_controller_t6";
const CASING: &str = "base:fission_core_casing_t3";

/// 池壁左右各离中线几格。
const HALF_X: i32 = 6;
/// 后壁在控制器后面几格。
const BACK_Z: i32 = 10;
/// 池底的高度。
const FLOOR_Y: i32 = -9;
/// 格架的层。
const GRID_Y: [i32; 2] = [-8, -7];
/// 格架的排。
const GRID_Z: [i32; 4] = [2, 4, 6, 8];

pub(super) fn block_names() -> Vec<String> {
    let mut out: Vec<String> = [
        CONTROLLER,
        POOL_GRID_BLOCK,
        CASING,
        ITEM_IN_BLOCK,
        ITEM_OUT_BLOCK,
    ]
    .map(str::to_owned)
    .into();
    out.extend(tiers(SHELL_PREFIX));
    out.extend(parts::blocks_of(BASIN_ID));
    out.extend(tiers(FLUID_IN_PREFIX));
    out
}

/// 乏燃料水池蓝图 JSON。
pub fn basin_blueprint_json() -> String {
    let mut shell = tiers(SHELL_PREFIX);
    shell.push(CASING.to_owned());
    let mut plan = Plan::new(BASIN_ID, &[CONTROLLER.to_owned()]);
    let hot = [ITEM_IN_BLOCK.to_owned()];
    let cooled = [ITEM_OUT_BLOCK.to_owned()];
    plan.port([-HALF_X, 0, 5], &hot, &shell, "item_in", false);
    plan.port([HALF_X, 0, 5], &cooled, &shell, "item_out", false);
    for x in [-2, 2] {
        let water = tiers(FLUID_IN_PREFIX);
        plan.port([x, 0, BACK_Z], &water, &shell, "fluid_in", false);
    }
    parts::place(&mut plan, BASIN_ID, &shell);
    for x in -HALF_X..=HALF_X {
        for z in 0..=BACK_Z {
            plan.wall([x, FLOOR_Y, z], &shell);
            if x.abs() < HALF_X && z != 0 && z != BACK_Z {
                continue;
            }
            for y in FLOOR_Y + 1..=0 {
                if [x, y, z] != [0, 0, 0] && !plan.taken([x, y, z]) {
                    plan.wall([x, y, z], &shell);
                }
            }
        }
    }
    let grid = [POOL_GRID_BLOCK.to_owned()];
    for y in GRID_Y {
        for z in GRID_Z {
            for x in (-4..=4).filter(|x| *x != 0) {
                plan.shell([x, y, z], &grid);
            }
        }
    }
    plan.json()
}
