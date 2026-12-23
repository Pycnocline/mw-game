//! 催化熔炉的小型蓝图（暂定布局）：控制器、外壳、一块线圈、四个物料口与一个能量口。
//!
//! 控制器 `base:catalyst_forge_controller` 在原点；每个口各占一格，各开各的窗口：
//!
//! - 外壳 `base:catalyst_forge_shell`：四个角 `[±1,0,±1]` 与后面 `[0,0,-1]`；前面 `[0,0,1]` 敞开，控制器露出来给人右键；
//! - 线圈 `base:catalyst_forge_coil_t6` 或 `_t7`：正上方 `[0,1,0]`，档位决定能炼什么；
//! - 物品入口 `[-1,0,0]`、物品出口 `[1,0,0]`、催化液入口 `[0,-1,1]`、残液出口 `[0,-1,-1]`；
//! - 汇聚阵列 `base:catalyst_converge_array`（可不装）：`[0,2,0]`；
//! - 能量口（6 或 7 档）：正下方 `[0,-1,0]`，电缆从它下面接进来。

use mw_world::BlockRegistry;

/// 蓝图编号。
pub const CATALYST_FORGE_ID: &str = "base:catalyst_forge_small";
/// 控制器方块。
pub const CATALYST_CONTROLLER: &str = "base:catalyst_forge_controller";
/// 外壳方块。
pub const CATALYST_SHELL: &str = "base:catalyst_forge_shell";
/// 第 n 级线圈方块名（6 或 7）。
pub fn catalyst_coil_name(n: u8) -> String {
    format!("base:catalyst_forge_coil_t{n}")
}
/// 汇聚阵列。
pub const CATALYST_ARRAY: &str = "base:catalyst_converge_array";
/// 物品入口。
pub const CATALYST_ITEM_IN: &str = "base:catalyst_forge_item_in";
/// 物品出口。
pub const CATALYST_ITEM_OUT: &str = "base:catalyst_forge_item_out";
/// 催化液入口。
pub const CATALYST_FLUID_IN: &str = "base:catalyst_forge_catalyst_in";
/// 残液出口。
pub const CATALYST_RESIDUE_OUT: &str = "base:catalyst_forge_residue_out";

/// 第 n 级能量口方块名（6 或 7）。
pub fn catalyst_energy_port_name(n: u8) -> String {
    format!("base:catalyst_forge_energy_port_t{n}")
}

/// 蓝图用到的全部方块名。
pub fn catalyst_forge_block_names() -> Vec<String> {
    let mut out: Vec<String> = [
        CATALYST_CONTROLLER,
        CATALYST_SHELL,
        CATALYST_ARRAY,
        CATALYST_ITEM_IN,
        CATALYST_ITEM_OUT,
        CATALYST_FLUID_IN,
        CATALYST_RESIDUE_OUT,
    ]
    .map(str::to_owned)
    .to_vec();
    out.extend([6, 7].map(catalyst_energy_port_name));
    out.extend([6, 7].map(catalyst_coil_name));
    out
}

fn cell(at: [i32; 3], blocks: &[String], port: Option<&str>, optional: bool) -> String {
    let [x, y, z] = at;
    let names: Vec<String> = blocks.iter().map(|n| format!("\"{n}\"")).collect();
    let port = port.map_or(String::new(), |p| format!(r#","port":"{p}""#));
    format!(
        r#"{{"at":[{x},{y},{z}],"blocks":[{}]{port},"optional":{optional}}}"#,
        names.join(",")
    )
}

/// 蓝图 JSON。
pub fn catalyst_forge_blueprint_json() -> String {
    let shell = [CATALYST_SHELL.to_owned()];
    let mut cells: Vec<String> = [[1, 0, 1], [1, 0, -1], [-1, 0, 1], [-1, 0, -1], [0, 0, -1]]
        .into_iter()
        .map(|at| cell(at, &shell, None, false))
        .collect();
    let coils = [6, 7].map(catalyst_coil_name);
    cells.push(cell([0, 1, 0], &coils, None, false));
    cells.push(cell([0, 2, 0], &[CATALYST_ARRAY.to_owned()], None, true));
    for (at, name, kind) in [
        ([-1, 0, 0], CATALYST_ITEM_IN, "item_in"),
        ([1, 0, 0], CATALYST_ITEM_OUT, "item_out"),
        ([0, -1, 1], CATALYST_FLUID_IN, "fluid_in"),
        ([0, -1, -1], CATALYST_RESIDUE_OUT, "fluid_out"),
    ] {
        cells.push(cell(at, &[name.to_owned()], Some(kind), false));
    }
    let energy = [6, 7].map(catalyst_energy_port_name);
    cells.push(cell([0, -1, 0], &energy, Some("power"), false));
    format!(
        r#"{{"id":"{CATALYST_FORGE_ID}","controllers":["{CATALYST_CONTROLLER}"],"cells":[{}]}}"#,
        cells.join(",")
    )
}

/// 蓝图；方块表缺任一方块时不给，旧宿主照常运行。
pub fn catalyst_forge_blueprints(blocks: &dyn BlockRegistry) -> Vec<String> {
    let all = catalyst_forge_block_names()
        .iter()
        .all(|n| blocks.lookup(n).is_some());
    all.then(catalyst_forge_blueprint_json)
        .into_iter()
        .collect()
}
