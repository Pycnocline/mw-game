//! 大型汽轮机（暂定布局）：3×3×6 的长机体，控制器在前面中心，其余表面是通用外壳 `base:shell_t1..t7`。
//!
//! 口位置（壳格兼作口位，不放口方块就仍是外壳）：
//! - 后面中心 `(0,0,5)`：进汽口 `base:turbine_steam_inlet_t3`；
//! - 下面 `(0,-1,3)`：冷凝水出口 `base:turbine_condensate_outlet_t3`；
//! - 上面 `(0,1,1)`：进汽阀 `base:steam_valve_t3`，放不放都成形，放了才按它设定进汽（设定界面留给接线方）；
//! - 左右面 `(±1,0,3)`：能量口，每个口按汽轮机一档额定功率上限输出，口数在运行时数。
//!
//! 叶轮不是结构格：它是装在控制器里的物品，由接线模块决定怎么装。

use super::plan::{surface, tiers, Plan};
use super::{ENERGY_PORT_PREFIX, SHELL_PREFIX};

/// 蓝图编号。
pub const TURBINE_ID: &str = "base:steam_turbine";
const CONTROLLER: &str = "base:turbine_controller_t3";
/// 进汽口方块。
pub const INLET_BLOCK: &str = "base:turbine_steam_inlet_t3";
/// 冷凝水出口方块。
pub const OUTLET_BLOCK: &str = "base:turbine_condensate_outlet_t3";
/// 进汽阀方块。
pub const VALVE_BLOCK: &str = "base:steam_valve_t3";

pub(super) fn block_names() -> Vec<String> {
    let mut out = vec![CONTROLLER.to_owned(), INLET_BLOCK.to_owned()];
    out.extend([OUTLET_BLOCK, VALVE_BLOCK].map(str::to_owned));
    out.extend(tiers(SHELL_PREFIX));
    out.extend(tiers(ENERGY_PORT_PREFIX));
    out
}

/// 大型汽轮机蓝图 JSON。
pub fn turbine_blueprint_json() -> String {
    let shell = tiers(SHELL_PREFIX);
    let power = tiers(ENERGY_PORT_PREFIX);
    let mut plan = Plan::new(TURBINE_ID, &[CONTROLLER.to_owned()]);
    plan.port(
        [0, 0, 5],
        &[INLET_BLOCK.to_owned()],
        &shell,
        "fluid_in",
        false,
    );
    plan.port(
        [0, -1, 3],
        &[OUTLET_BLOCK.to_owned()],
        &shell,
        "fluid_out",
        false,
    );
    plan.port([-1, 0, 3], &power, &shell, "power", false);
    plan.port([1, 0, 3], &power, &shell, "power", false);
    let mut valve_or_shell = vec![VALVE_BLOCK.to_owned()];
    valve_or_shell.extend(shell.iter().cloned());
    plan.shell([0, 1, 1], &valve_or_shell);
    for at in surface([-1, -1, 0], [1, 1, 5]) {
        if at != [0, 0, 0] && !plan.taken(at) {
            plan.shell(at, &shell);
        }
    }
    plan.json()
}
