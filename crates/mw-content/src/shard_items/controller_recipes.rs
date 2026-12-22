//! 工厂控制器和控制线缆的合成配方，接在分片物品之后；数值暂定。

use super::PROVISIONAL_PREFIX;
use serde_json::{json, Value};

pub(super) fn controller_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let needed = [
        "controller",
        "control_cable",
        "signal_wire",
        "iron_ingot",
        "chest",
    ];
    if !needed.iter().all(|key| exists(key)) {
        return Vec::new();
    }
    vec![
        json!({"id": format!("{PROVISIONAL_PREFIX}control_cable"), "station": "workbench",
        "shape": ["WIW"], "key": {"W": "signal_wire", "I": "iron_ingot"},
        "output": {"item": "control_cable", "count": 6}}),
        json!({"id": format!("{PROVISIONAL_PREFIX}controller"), "station": "workbench",
        "shape": ["IWI", "WCW", "IWI"],
        "key": {"I": "iron_ingot", "W": "signal_wire", "C": "chest"},
        "output": {"item": "controller", "count": 1}}),
    ]
}
