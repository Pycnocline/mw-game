//! 冶炼结构蓝图（暂定布局，待设计）：控制器、炉膛节伸缩段、外壳与能量口。
//!
//! 蓝图表（`industry_structures_2`）只给出控制器的档位范围，炉膛段数与工位规则在
//! `industry_structures_1`，没有给出外壳格与端口位置。这里的格子布局是暂定的最小结构：
//!
//! - 控制器在原点，上、下、左侧各一格外壳，右侧（+z）一格能量口，必须有；
//! - 炉膛沿 +x 伸出，每节一格炉膛，上、下与两侧各一格外壳；
//! - 最后一节后面一格外壳作端盖，段数 3 至 7 节。
//!
//! 外壳不限档位（1 至 7 档都可以），能量口不限档位，实际供电档位取控制器与能量口中较低者。
//! 物料口、流体口、耗材口与排放口目前不在蓝图里，待设计。

use crate::industry_structures_1::{CHAMBER_MAX, CHAMBER_MIN};
use crate::industry_structures_2::controllers_of;

/// 蓝图编号。
pub const SMELTER_ID: &str = "base:smelter";
/// 炉膛节方块。
pub const CHAMBER_BLOCK: &str = "base:smelter_chamber";
/// 蓝图表里冶炼结构的蓝图物品。
pub const SMELTER_BLUEPRINT_ITEM: &str = "base:blueprint_smelter";

fn names(prefix: &str) -> Vec<String> {
    (1..=7).map(|t| format!("\"{prefix}_t{t}\"")).collect()
}

/// 冶炼结构蓝图 JSON，由蓝图表与炉膛段数规则生成，方块名按 `Blueprint::from_json` 解析。
pub fn smelter_blueprint_json() -> String {
    let controllers: Vec<String> = controllers_of(SMELTER_BLUEPRINT_ITEM)
        .iter()
        .map(|c| format!("\"{c}\""))
        .collect();
    let shell = names("base:shell").join(",");
    let port = names("base:port_energy").join(",");
    let side = |at: &str| format!(r#"{{"at":{at},"blocks":[{shell}]}}"#);
    let around = ["[0,1,0]", "[0,-1,0]", "[0,0,-1]"].map(side).join(",");
    let ring = ["[1,1,0]", "[1,-1,0]", "[1,0,1]", "[1,0,-1]"]
        .map(side)
        .join(",");
    format!(
        r#"{{"id":"{SMELTER_ID}","controllers":[{}],"cells":[{around},
 {{"at":[0,0,1],"blocks":[{port}],"port":"power","optional":false}}],
 "telescope":{{"step":[1,0,0],"min":{CHAMBER_MIN},"max":{CHAMBER_MAX},
  "cells":[{{"at":[1,0,0],"blocks":["{CHAMBER_BLOCK}"]}},{ring}],
  "tail":[{}]}}}}"#,
        controllers.join(","),
        side("[1,0,0]"),
    )
}

/// 蓝图用到的全部方块名：控制器、炉膛、七档外壳与七档能量口。
pub fn smelter_block_names() -> Vec<String> {
    let mut out = controllers_of(SMELTER_BLUEPRINT_ITEM);
    out.push(CHAMBER_BLOCK.to_owned());
    out.extend((1..=7).map(|t| format!("base:shell_t{t}")));
    out.extend((1..=7).map(|t| format!("base:port_energy_t{t}")));
    out
}
