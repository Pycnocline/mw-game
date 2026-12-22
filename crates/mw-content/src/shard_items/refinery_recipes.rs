//! 炼化的手工规则配方（待平衡）。催化剂：装配机拿铝板作载体、铁锭作活性料压出来，从电气时代起。
//! 彩色涂料：厂里只调白色，装配机加一份颜料改色。

use serde_json::{json, Value};

use super::balance::PROVISIONAL_PREFIX;

/// 一次出的份数、工时（毫秒）与能耗。
const BATCH: u32 = 4;
const TIME_MS: u64 = 4000;
const ENERGY: u64 = 120;

/// 各色涂料与它的颜料。
const PAINTS: [(&str, &str); 7] = [
    ("paint_black", "powder_carbon"),
    ("paint_red", "dye_red"),
    ("paint_orange", "dye_orange"),
    ("paint_yellow", "dye_yellow"),
    ("paint_green", "dye_green"),
    ("paint_blue", "dye_blue"),
    ("paint_purple", "dye_violet"),
];

/// 催化剂与改色配方；缺任何一种料或成品的那条不给。
pub(super) fn refinery_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let all = |keys: &[&str]| keys.iter().all(|k| exists(k));
    let mut out = Vec::new();
    if all(&["catalyst", "plate_aluminum", "ingot_iron"]) {
        out.push(
            json!({"id": format!("{PROVISIONAL_PREFIX}catalyst"), "station": "assembler",
            "output": {"item": "catalyst", "count": BATCH},
            "inputs": [{"item": "plate_aluminum", "count": 1}, {"item": "ingot_iron", "count": 1}],
            "time_ms": TIME_MS, "energy": ENERGY}),
        );
    }
    for (paint, pigment) in PAINTS {
        if all(&["paint_white", paint, pigment]) {
            out.push(
                json!({"id": format!("{PROVISIONAL_PREFIX}{paint}"), "station": "assembler",
                "output": {"item": paint, "count": BATCH},
                "inputs": [{"item": "paint_white", "count": BATCH}, {"item": pigment, "count": 1}],
                "time_ms": TIME_MS, "energy": ENERGY}),
            );
        }
    }
    out
}
