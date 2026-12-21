//! 大型焚烧炉（暂定布局）：3×3×3 的炉体，控制器在前面中心，其余表面是内衬 `base:incinerator_large_liner_t3`；
//! 炉顶后侧再立一根三格高的烟囱 `(0,2..4,2)`，同样是内衬。
//!
//! 口位置（壳格兼作口位，不放口方块就仍是内衬）：
//! - 左面中心 `(-1,0,1)`：物料入口，放固体废料（秸秆、焦油渣、塑料边角）；
//! - 上面中心 `(0,1,1)`：流体入口，放液体废料（废溶剂）；
//! - 下面中心 `(0,-1,1)`：出料口，出灰；
//! - 右面中心 `(1,0,1)` 与后面中心 `(0,0,2)`：能量口，每个口 270 单位/秒（分片 `output_cap_per_port`），口数在运行时数。

use super::plan::{surface, tiers, Plan};
use super::{ENERGY_PORT_PREFIX, FLUID_IN_BLOCK, ITEM_IN_BLOCK, ITEM_OUT_BLOCK};

/// 蓝图编号。
pub const INCINERATOR_ID: &str = "base:large_incinerator";
const CONTROLLER: &str = "base:incinerator_large_controller_t3";
const LINER: &str = "base:incinerator_large_liner_t3";

pub(super) fn block_names() -> Vec<String> {
    let mut out = vec![CONTROLLER.to_owned(), LINER.to_owned()];
    out.extend(tiers(ENERGY_PORT_PREFIX));
    out.extend([ITEM_IN_BLOCK, ITEM_OUT_BLOCK, FLUID_IN_BLOCK].map(str::to_owned));
    out
}

/// 大型焚烧炉蓝图 JSON。
pub fn incinerator_blueprint_json() -> String {
    let liner = [LINER.to_owned()];
    let power = tiers(ENERGY_PORT_PREFIX);
    let mut plan = Plan::new(INCINERATOR_ID, &[CONTROLLER.to_owned()]);
    plan.port(
        [-1, 0, 1],
        &[ITEM_IN_BLOCK.to_owned()],
        &liner,
        "item_in",
        false,
    );
    plan.port(
        [0, 1, 1],
        &[FLUID_IN_BLOCK.to_owned()],
        &liner,
        "fluid_in",
        false,
    );
    plan.port(
        [0, -1, 1],
        &[ITEM_OUT_BLOCK.to_owned()],
        &liner,
        "item_out",
        false,
    );
    plan.port([1, 0, 1], &power, &liner, "power", false);
    plan.port([0, 0, 2], &power, &liner, "power", false);
    for at in surface([-1, -1, 0], [1, 1, 2]) {
        if at != [0, 0, 0] && !plan.taken(at) {
            plan.shell(at, &liner);
        }
    }
    for y in 2..=4 {
        plan.shell([0, y, 2], &liner);
    }
    plan.json()
}
