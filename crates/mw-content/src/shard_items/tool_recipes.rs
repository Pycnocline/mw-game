//! 手持工具的暂定配方（待平衡）。分片只登记了工具本身，没有给原料；编号带 `shardm_` 前缀。

use serde_json::{json, Value};

use super::balance::PROVISIONAL_PREFIX;

/// 手持工具配方。`exists` 判断物品键是否已登记，缺料的跳过。
pub fn tool_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    if !["cable_cutter", "iron_ingot", "stick"]
        .into_iter()
        .all(exists)
    {
        return Vec::new();
    }
    // 线缆钳：两片铁钳口、一根铁轴、两根木柄。
    vec![
        json!({"id": format!("{PROVISIONAL_PREFIX}tool_cable_cutter"),
        "station": "workbench", "shape": ["I I", " I ", "S S"],
        "key": {"I": "iron_ingot", "S": "stick"},
        "output": {"item": "cable_cutter", "count": 1}}),
    ]
}
