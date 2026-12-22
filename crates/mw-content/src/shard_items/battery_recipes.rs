//! 首级电池的暂定配方（待平衡）：电池从电气时代起，外壳用铝。
//!
//! 更高级的电池在 [`super::shell_recipes`] 里由低一级电池合成，所以整条储能线都随铝后移。
//! 编号带 `shardm_` 前缀。炼铝不需要电池：一档发电机经变压器就能带三档电解机。

use serde_json::{json, Value};

use super::balance::PROVISIONAL_PREFIX;

/// 装配机做一个的工时与能耗。
const TIME_MS: u64 = 6000;
const ENERGY: u64 = 120;

/// 工作台与装配机各一条。`exists` 判断物品键是否已登记，缺任何一样就整组跳过。
pub fn battery_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    const NEEDED: [&str; 5] = [
        "plate_aluminum",
        "copper_ingot",
        "copper_plate",
        "circuit",
        "battery",
    ];
    if !NEEDED.iter().all(|k| exists(k)) {
        return Vec::new();
    }
    vec![
        json!({"id": format!("{PROVISIONAL_PREFIX}battery"), "station": "workbench",
            "shape": ["PIP", "ICI", "PIP"],
            "key": {"P": "plate_aluminum", "I": "copper_ingot", "C": "circuit"},
            "output": {"item": "battery", "count": 1}}),
        json!({"id": format!("{PROVISIONAL_PREFIX}asm_battery"), "station": "assembler",
            "output": {"item": "battery", "count": 1},
            "inputs": [{"item": "plate_aluminum", "count": 4}, {"item": "copper_plate", "count": 2},
                {"item": "circuit", "count": 1}],
            "time_ms": TIME_MS, "energy": ENERGY}),
    ]
}
