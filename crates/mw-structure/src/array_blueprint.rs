//! 储能阵列蓝图（暂定布局，待设计）：控制器、储能单元节伸缩段、外壳与能量口。
//!
//! 设计稿（`docs/design/power/energy-storage.md`）只给出组成：控制器、外壳、储能单元和任意个能量口，
//! 没有给出格子位置。这里的布局是暂定的最小结构：
//!
//! - 控制器在原点，上、下、背面（-z）各一格外壳，右侧（+z）一格能量口，必须有；
//! - 单元沿 +x 伸出，每节一格储能单元，上、下各一格外壳，+z 一格可放外壳也可放能量口（多口），-z 一格外壳；
//! - 最后一节后面一格外壳作端盖，一至六十四节。
//!
//! 外壳档位与单元档位在蓝图里不限，是否够格（一代单元要三档外壳、二代五档、三代七档）和能量口档位是否与电网段一致，
//! 由成形后的接线按方块名检查。

/// 蓝图编号。
pub const ARRAY_ID: &str = "base:storage_array";
/// 控制器方块。
pub const ARRAY_CONTROLLER: &str = "base:storage_array_controller";
/// 储能单元方块：一至三代（外壳档位 3、5、7），后接空白占位与一代半、二代半（外壳档位 4、6）。
/// 只能往后加，接线模块按这个顺序对照规则库。
pub const ARRAY_CELLS: [&str; 6] = [
    "base:array_cell_t3",
    "base:array_cell_t5",
    "base:array_cell_t7",
    "base:array_cell_blank",
    "base:array_cell_t4",
    "base:array_cell_t6",
];
/// 外壳方块：三、五、七档，后接零、一、二、四、六档（后期储能组）。
pub const ARRAY_SHELLS: [&str; 8] = [
    "base:structure_shell_t3",
    "base:structure_shell_t5",
    "base:structure_shell_t7",
    "base:structure_shell_t0",
    "base:structure_shell_t1",
    "base:structure_shell_t2",
    "base:structure_shell_t4",
    "base:structure_shell_t6",
];
/// 最少与最多的单元节数。
pub const ARRAY_MIN: u32 = 1;
pub const ARRAY_MAX: u32 = 64;

fn list(names: &[String]) -> String {
    names
        .iter()
        .map(|n| format!("\"{n}\""))
        .collect::<Vec<_>>()
        .join(",")
}

/// 一至七档、宽 1、2、4 的能量口方块名。
pub fn energy_port_names() -> Vec<String> {
    (1..=7)
        .flat_map(|t| [1, 2, 4].map(|w| format!("base:energy_port_t{t}_w{w}")))
        .collect()
}

/// 蓝图用到的全部方块名。
pub fn array_block_names() -> Vec<String> {
    let mut out = vec![ARRAY_CONTROLLER.to_owned()];
    out.extend(ARRAY_CELLS.map(str::to_owned));
    out.extend(ARRAY_SHELLS.map(str::to_owned));
    out.extend(energy_port_names());
    out
}

/// 储能阵列蓝图 JSON，方块名按 `Blueprint::from_json` 解析。
pub fn array_blueprint_json() -> String {
    let shell = list(&ARRAY_SHELLS.map(str::to_owned));
    let cells = list(&ARRAY_CELLS.map(str::to_owned));
    let ports = list(&energy_port_names());
    let side = |at: &str| format!(r#"{{"at":{at},"blocks":[{shell}]}}"#);
    // 壳格兼作口位：能量口排在外壳前面，该格放哪个都成形。
    let io = |at: &str| {
        format!(r#"{{"at":{at},"blocks":[{ports},{shell}],"port":"power","optional":false}}"#)
    };
    let around = ["[0,1,0]", "[0,-1,0]", "[0,0,-1]"].map(side).join(",");
    let ring = ["[1,1,0]", "[1,-1,0]", "[1,0,-1]"].map(side).join(",");
    format!(
        r#"{{"id":"{ARRAY_ID}","controllers":["{ARRAY_CONTROLLER}"],"cells":[{around},
 {{"at":[0,0,1],"blocks":[{ports}],"port":"power","optional":false}}],
 "telescope":{{"step":[1,0,0],"min":{ARRAY_MIN},"max":{ARRAY_MAX},
  "cells":[{{"at":[1,0,0],"blocks":[{cells}]}},{ring},{}],
  "tail":[{}]}}}}"#,
        io("[1,0,1]"),
        side("[1,0,0]"),
    )
}
