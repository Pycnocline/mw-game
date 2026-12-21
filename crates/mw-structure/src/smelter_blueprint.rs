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
//!
//! 物料口（暂定）：控制器背面（-z）与炉尾端盖这两格既可放外壳，也可放物料口方块。
//! 背面放 `base:port_item_in` 是物料入口，端盖放 `base:port_item_out` 是出料口；不放口方块就仍是外壳，
//! 所以没有物料口的结构照旧成形。蓝图检查把这两格都记为口位置，调用方要按方块名区分真口和外壳
//! （见 [`ITEM_IN_BLOCK`]、[`ITEM_OUT_BLOCK`]）。
//!
//! 流体入口（暂定）：控制器上方（+y）一格既可放外壳，也可放 `base:port_fluid_in_t1`，作炉衬冷却用的
//! 冷却液入口；不放就仍是外壳，没有流体口的炉子不要求冷却液。
//!
//! 耗材口与排放口（暂定）：控制器背向炉膛一侧（-x）可放 `base:port_supply`，其上方可放 `base:port_exhaust`；
//! 两格都可以空着（空气），旧结构不受影响。排放口上方再有两格可空的外壳（-x 方向立柱，y 为 2、3），
//! 放满就是一根烟囱；它们只是外观部位，不参与任何口规则。炉衬在目录里只是物品，所以“炉衬格”不占结构格，
//! 是耗材口里装炉衬物品的一格（见 `mw_mod_machine` 的冶炼炉口规则）。

use crate::industry_structures_1::{CHAMBER_MAX, CHAMBER_MIN};
use crate::industry_structures_2::controllers_of;
use crate::power_plants::WINDOW;

/// 蓝图编号。
pub const SMELTER_ID: &str = "base:smelter";
/// 炉膛节方块。
pub const CHAMBER_BLOCK: &str = "base:smelter_chamber";
/// 物料入口方块，放在控制器背面（暂定）。
pub const ITEM_IN_BLOCK: &str = "base:port_item_in";
/// 出料口方块，放在炉尾端盖（暂定）。
pub const ITEM_OUT_BLOCK: &str = "base:port_item_out";
/// 流体入口方块，放在控制器上方（暂定），炉衬冷却用的冷却液入口。
pub const FLUID_IN_BLOCK: &str = "base:port_fluid_in_t1";

/// 流体入口七档的方块名：档位越高口罐越大，都能当炉衬冷却的入口。
pub fn fluid_in_blocks() -> Vec<String> {
    (1..=7)
        .map(|t| format!("base:port_fluid_in_t{t}"))
        .collect()
}
/// 耗材口方块，放在控制器背向炉膛的一侧（-x，暂定）：存耐火砖，并有一格装炉衬。
pub const SUPPLY_BLOCK: &str = "base:port_supply";
/// 排放口方块，放在耗材口上方（暂定）：接每批副产的烟尘，放不下就不放行新批。
pub const EXHAUST_BLOCK: &str = "base:port_exhaust";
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
    let side = |at: &str| format!(r#"{{"at":{at},"blocks":[{shell},"{WINDOW}"]}}"#);
    // 壳格兼作口位：口方块排在外壳前面，该格放哪个都成形。
    let io = |at: &str, block: &str, kind: &str| {
        format!(r#"{{"at":{at},"blocks":["{block}",{shell}],"port":"{kind}","optional":false}}"#)
    };
    let fluids = names("base:port_fluid_in").join(",");
    let around = side("[0,-1,0]");
    let top = format!(
        r#"{{"at":[0,1,0],"blocks":[{fluids},{shell}],"port":"fluid_in","optional":false}}"#
    );
    let back = io("[0,0,-1]", ITEM_IN_BLOCK, "item_in");
    // 耗材口与排放口是可空的口位：不放就是空气，旧结构照旧成形，放了才成为口。
    let opt = |at: &str, block: &str, kind: &str| {
        format!(r#"{{"at":{at},"blocks":["{block}"],"port":"{kind}","optional":true}}"#)
    };
    let supply = opt("[-1,0,0]", SUPPLY_BLOCK, "supply");
    let exhaust = opt("[-1,1,0]", EXHAUST_BLOCK, "exhaust");
    // 烟囱：排放口上方两格外壳，可空；放了就是一根立在炉尾的烟道，没有烟囱的旧结构照旧成形。
    let flue = ["[-1,2,0]", "[-1,3,0]"]
        .map(|at| format!(r#"{{"at":{at},"blocks":[{shell}],"optional":true}}"#));
    let flue = flue.join(",");
    let ring = ["[1,1,0]", "[1,-1,0]", "[1,0,1]", "[1,0,-1]"]
        .map(side)
        .join(",");
    format!(
        r#"{{"id":"{SMELTER_ID}","controllers":[{}],"cells":[{around},{top},{back},{supply},{exhaust},{flue},
 {{"at":[0,0,1],"blocks":[{port}],"port":"power","optional":false}}],
 "telescope":{{"step":[1,0,0],"min":{CHAMBER_MIN},"max":{CHAMBER_MAX},
  "cells":[{{"at":[1,0,0],"blocks":["{CHAMBER_BLOCK}"]}},{ring}],
  "tail":[{}]}}}}"#,
        controllers.join(","),
        io("[1,0,0]", ITEM_OUT_BLOCK, "item_out"),
    )
}

/// 蓝图用到的全部方块名：控制器、炉膛、七档外壳、七档能量口、两种物料口、流体入口、耗材口与排放口。
pub fn smelter_block_names() -> Vec<String> {
    let mut out = controllers_of(SMELTER_BLUEPRINT_ITEM);
    out.push(CHAMBER_BLOCK.to_owned());
    out.extend((1..=7).map(|t| format!("base:shell_t{t}")));
    out.extend((1..=7).map(|t| format!("base:port_energy_t{t}")));
    out.extend(fluid_in_blocks());
    out.extend([ITEM_IN_BLOCK, ITEM_OUT_BLOCK, SUPPLY_BLOCK, EXHAUST_BLOCK].map(str::to_owned));
    out
}
