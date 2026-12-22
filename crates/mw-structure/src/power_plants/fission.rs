//! 裂变堆芯（暂定布局）：7×7 的堆壳平面，中间是 5×5 的堆芯井，井口朝上敞开。
//!
//! - 底层 `y=-1`：整层 7×7 堆壳 `base:fission_core_casing_t3`；
//! - 中层 `y=0`：外圈一圈堆壳（`|x|=3` 或 `z=0`、`z=6`），控制器在前面中心 `(0,0,0)`；
//! - 顶层 `y=1`：外圈一圈堆壳，井口不封，玩家从上面放入或取出燃料棒、慢化块与散热片；
//! - 堆芯井 `x∈[-2,2]`、`z∈[1,5]`、`y=0`：25 格，**不是蓝图格**。接线模块读这 25 格里放的是燃料棒、慢化块、
//!   散热片还是别的，由此得到堆芯布局；
//! - 四角 `y=2`：四根堆壳立柱 `(±3,2,0)`、`(±3,2,6)`，让堆体有四根高出井口的角柱；
//! - 能量口：左右面中心 `(±3,0,3)`，口方块排在堆壳前面，不放就仍是堆壳；
//! - 选配的蒸汽回路在后面 `z=6`：进水口 `(0,0,6)`，蒸汽口 `(±2,0,6)`，不放也仍是堆壳或观察窗。

use super::plan::{surface, tiers, Plan, WINDOW};
use super::{ENERGY_PORT_PREFIX, FLUID_IN_BLOCK};

/// 蓝图编号。
pub const FISSION_ID: &str = "base:fission_core";
/// 堆芯井的行数与列数（沿 z 与沿 x），与规则库的五行五列棋盘一致。
pub const FISSION_ROWS: i32 = 5;
const CONTROLLER: &str = "base:fission_core_controller_t3";
const CASING: &str = "base:fission_core_casing_t3";
/// 燃料棒方块。
pub const FISSION_ROD_BLOCK: &str = "base:fission_fuel_rod";
/// 慢化块方块。
pub const MODERATOR_BLOCK: &str = "base:fission_moderator";
/// 散热片方块。
pub const SINK_BLOCK: &str = "base:fission_heat_sink";
/// 堆壳加固板方块：放进堆芯井的一格，给堆壳加容量。
pub const PLATING_BLOCK: &str = "base:fission_plating";
/// 冷却剂缓存块方块：放进堆芯井的一格，应急吸热一次。
pub const COOLANT_CELL_BLOCK: &str = "base:fission_coolant_cell";
/// 堆芯蒸汽口方块：把散热片带不走的热烧成蒸汽。
pub const STEAM_PORT_BLOCK: &str = "base:fission_steam_port_t3";
/// 进水口相对控制器的位置，设备朝北。
pub const FISSION_WATER_CELL: [i32; 3] = [0, 0, 6];
/// 两个蒸汽口相对控制器的位置，设备朝北。
pub const FISSION_STEAM_CELLS: [[i32; 3]; 2] = [[-2, 0, 6], [2, 0, 6]];

pub(super) fn block_names() -> Vec<String> {
    let mut out = vec![CONTROLLER.to_owned(), CASING.to_owned()];
    out.extend(
        [
            FISSION_ROD_BLOCK,
            MODERATOR_BLOCK,
            SINK_BLOCK,
            PLATING_BLOCK,
            COOLANT_CELL_BLOCK,
            STEAM_PORT_BLOCK,
            FLUID_IN_BLOCK,
        ]
        .map(str::to_owned),
    );
    out.extend(tiers(ENERGY_PORT_PREFIX));
    out
}

/// 堆芯井第 `row` 行、第 `col` 列（各 0 至 4）相对控制器的位置，设备朝北。
pub fn well_cell(row: i32, col: i32) -> [i32; 3] {
    [col - 2, 0, row + 1]
}

/// 裂变堆芯蓝图 JSON。
pub fn fission_blueprint_json() -> String {
    let casing = [CASING.to_owned()];
    let power = tiers(ENERGY_PORT_PREFIX);
    let mut plan = Plan::new(FISSION_ID, &[CONTROLLER.to_owned()]);
    plan.port([3, 0, 3], &power, &casing, "power", false);
    plan.port([-3, 0, 3], &power, &casing, "power", false);
    let wall = [CASING.to_owned(), WINDOW.to_owned()];
    let water = [FLUID_IN_BLOCK.to_owned()];
    plan.port(FISSION_WATER_CELL, &water, &wall, "fluid_in", false);
    let steam = [STEAM_PORT_BLOCK.to_owned()];
    for at in FISSION_STEAM_CELLS {
        plan.port(at, &steam, &wall, "fluid_out", false);
    }
    for at in surface([-3, -1, 0], [3, 1, 6]) {
        let [x, y, z] = at;
        let ring = x.abs() == 3 || z == 0 || z == 6;
        let floor = y == -1;
        if at != [0, 0, 0] && !plan.taken(at) && (floor || ring) {
            plan.wall(at, &casing);
        }
    }
    for x in [-3, 3] {
        for z in [0, 6] {
            plan.shell([x, 2, z], &casing);
        }
    }
    plan.json()
}
