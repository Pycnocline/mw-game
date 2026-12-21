//! 富集燃料堆（暂定布局）：3×3×3 的堆体，控制器在前面中心，其余表面是堆壳 `base:enriched_reactor_casing_t4`，
//! 顶面四角再各立一根堆壳立柱 `(±1,2,0)`、`(±1,2,2)`。
//!
//! 口位置（壳格兼作口位，不放口方块就仍是堆壳）：
//! - 左面中心 `(-1,0,1)`：冷却液口 `base:reactor_coolant_port_t4`；
//! - 右面中心 `(1,0,1)`：增益液口 `base:reactor_booster_port_t4`；
//! - 下面中心 `(0,-1,1)`：废液口 `base:reactor_waste_port_t4`；
//! - 上面中心 `(0,1,1)`：燃料口，放一档流体入口 `base:port_fluid_in_t1`，富集液从这里进；
//! - 后面一排 `(0,0,2)`、`(±1,0,2)`：三个能量口，每个按四档额定功率上限输出（分片 `port_count` 为 3）。

use super::plan::{surface, tiers, Plan};
use super::{ENERGY_PORT_PREFIX, FLUID_IN_BLOCK};

/// 蓝图编号。
pub const ENRICHED_ID: &str = "base:enriched_reactor";
const CONTROLLER: &str = "base:enriched_reactor_controller_t4";
const CASING: &str = "base:enriched_reactor_casing_t4";
/// 冷却液口方块。
pub const COOLANT_BLOCK: &str = "base:reactor_coolant_port_t4";
/// 增益液口方块。
pub const BOOSTER_BLOCK: &str = "base:reactor_booster_port_t4";
/// 废液口方块。
pub const WASTE_BLOCK: &str = "base:reactor_waste_port_t4";

pub(super) fn block_names() -> Vec<String> {
    let mut out = vec![CONTROLLER.to_owned(), CASING.to_owned()];
    out.extend([COOLANT_BLOCK, BOOSTER_BLOCK, WASTE_BLOCK, FLUID_IN_BLOCK].map(str::to_owned));
    out.extend(tiers(ENERGY_PORT_PREFIX));
    out
}

/// 富集燃料堆蓝图 JSON。
pub fn enriched_blueprint_json() -> String {
    let casing = [CASING.to_owned()];
    let power = tiers(ENERGY_PORT_PREFIX);
    let mut plan = Plan::new(ENRICHED_ID, &[CONTROLLER.to_owned()]);
    plan.port(
        [-1, 0, 1],
        &[COOLANT_BLOCK.to_owned()],
        &casing,
        "fluid_in",
        false,
    );
    plan.port(
        [1, 0, 1],
        &[BOOSTER_BLOCK.to_owned()],
        &casing,
        "fluid_in",
        false,
    );
    plan.port(
        [0, -1, 1],
        &[WASTE_BLOCK.to_owned()],
        &casing,
        "fluid_out",
        false,
    );
    plan.port(
        [0, 1, 1],
        &[FLUID_IN_BLOCK.to_owned()],
        &casing,
        "fluid_in",
        false,
    );
    for x in -1..=1 {
        plan.port([x, 0, 2], &power, &casing, "power", false);
    }
    for at in surface([-1, -1, 0], [1, 1, 2]) {
        if at != [0, 0, 0] && !plan.taken(at) {
            plan.shell(at, &casing);
        }
    }
    for x in [-1, 1] {
        for z in [0, 2] {
            plan.shell([x, 2, z], &casing);
        }
    }
    plan.json()
}
