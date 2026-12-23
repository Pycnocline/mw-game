//! 整机汽轮机组（暂定布局）：五十四格长的一根机组，控制器在励磁机一头，进汽在另一头。
//!
//! 机组沿 z 分段，每段是一个切角的方筒，只要外皮，里面空着。各段（起止 z、半宽、切角）：
//! - 励磁机 0–2，3×3；
//! - 发电机 3–14，7×7；
//! - 联轴器 15–16，3×3；
//! - 三级低压缸 17–23、27–33、37–43，9×9；
//! - 缸间的颈 24–26、34–36、44–46，5×5；
//! - 高压缸 47–53，7×7。
//!
//! 口（壳格兼作口位，不放口方块就仍是外壳）：
//! - 高压缸端面 `(±2,0,53)`、`(0,±2,53)`：四个进汽口 `base:turbine_steam_inlet_t3`；
//! - 每级低压缸下面隔四格两个，共六个冷凝水出口 `base:turbine_condensate_outlet_t3`；
//! - 每级低压缸一侧 `(-4,0,z)` 一个冷水入口 `base:port_fluid_in_t*`，对面 `(4,0,z)` 一个温水出口
//!   `base:port_fluid_out_t*`，接上就能用余热，不接不影响发电；
//! - 发电机两侧 `(±3,0,6)`、`(±3,0,11)`：四个能量口。
//!
//! 叶轮固定在机组里，不用玩家装。

use super::parts;
use super::plan::{tiers, Plan, WINDOW};
use super::{ENERGY_PORT_PREFIX, FLUID_IN_PREFIX, INLET_BLOCK, OUTLET_BLOCK, SHELL_PREFIX};

/// 流体出口方块名前缀，后接 `_t1` 至 `_t7`。
pub const FLUID_OUT_PREFIX: &str = "base:port_fluid_out";
/// 蓝图编号。
pub const GRAND_TURBINE_ID: &str = "base:grand_turbine";
const CONTROLLER: &str = "base:grand_turbine_controller_t6";

/// 各段：起止 z（含）、半宽、横竖偏移之和的上限（切角）。
const PARTS: [(i32, i32, i32, i32); 10] = [
    (0, 2, 1, 2),
    (3, 14, 3, 5),
    (15, 16, 1, 2),
    (17, 23, 4, 6),
    (24, 26, 2, 3),
    (27, 33, 4, 6),
    (34, 36, 2, 3),
    (37, 43, 4, 6),
    (44, 46, 2, 3),
    (47, 53, 3, 5),
];
/// 冷凝水出口的 z。
const OUTLET_Z: [i32; 6] = [18, 22, 28, 32, 38, 42];
/// 冷水入口与温水出口的 z，每级低压缸正中。
const WARM_Z: [i32; 3] = [20, 30, 40];

pub(super) fn block_names() -> Vec<String> {
    let mut out: Vec<String> = [CONTROLLER, INLET_BLOCK, OUTLET_BLOCK]
        .map(str::to_owned)
        .into();
    out.extend(tiers(SHELL_PREFIX));
    out.extend(parts::blocks_of(GRAND_TURBINE_ID));
    out.extend(tiers(ENERGY_PORT_PREFIX));
    out.extend(tiers(FLUID_IN_PREFIX));
    out.extend(tiers(FLUID_OUT_PREFIX));
    out
}

/// 这一格在不在机组的外形里（外皮和里面都算）。
pub(super) fn solid([x, y, z]: [i32; 3]) -> bool {
    PARTS.iter().any(|&(from, to, half, corner)| {
        (from..=to).contains(&z)
            && x.abs() <= half
            && y.abs() <= half
            && x.abs() + y.abs() <= corner
    })
}

/// 外皮：自己在外形里，六面邻格至少有一格不在。
fn skin([x, y, z]: [i32; 3]) -> bool {
    solid([x, y, z])
        && [
            [x - 1, y, z],
            [x + 1, y, z],
            [x, y - 1, z],
            [x, y + 1, z],
            [x, y, z - 1],
            [x, y, z + 1],
        ]
        .iter()
        .any(|&p| !solid(p))
}

/// 整机汽轮机组蓝图 JSON。
pub fn grand_turbine_blueprint_json() -> String {
    let shell = tiers(SHELL_PREFIX);
    let power = tiers(ENERGY_PORT_PREFIX);
    let inlet = [INLET_BLOCK.to_owned()];
    let outlet = [OUTLET_BLOCK.to_owned()];
    let mut plan = Plan::new(GRAND_TURBINE_ID, &[CONTROLLER.to_owned()]);
    for at in [[-2, 0, 53], [2, 0, 53], [0, -2, 53], [0, 2, 53]] {
        plan.port(at, &inlet, &shell, "fluid_in", false);
    }
    for z in OUTLET_Z {
        plan.port([0, -4, z], &outlet, &shell, "fluid_out", false);
    }
    let (cold, warm) = (tiers(FLUID_IN_PREFIX), tiers(FLUID_OUT_PREFIX));
    // 不接温水的机组这里是普通外皮，和别处一样可以开窗。
    let skin_or_window = [shell.clone(), vec![WINDOW.to_owned()]].concat();
    for z in WARM_Z {
        plan.port([-4, 0, z], &cold, &skin_or_window, "fluid_in", false);
        plan.port([4, 0, z], &warm, &skin_or_window, "fluid_out", false);
    }
    for z in [6, 11] {
        plan.port([-3, 0, z], &power, &shell, "power", false);
        plan.port([3, 0, z], &power, &shell, "power", false);
    }
    parts::place(&mut plan, GRAND_TURBINE_ID, &shell);
    for z in 0..=53 {
        for y in -4..=4 {
            for x in -4..=4 {
                let at = [x, y, z];
                if at != [0, 0, 0] && skin(at) && !plan.taken(at) {
                    plan.wall(at, &shell);
                }
            }
        }
    }
    plan.json()
}
