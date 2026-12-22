//! 换算抽屉的暂定合成配方（待平衡）：四块木板加四个铁锭。

use serde_json::{json, Value};

use super::balance::PROVISIONAL_PREFIX;

/// 抽屉与原料都已登记时给出这条工作台配方，否则为空。
pub(super) fn drawer_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    if !["drawer_convert", "plank", "iron_ingot"]
        .iter()
        .all(|key| exists(key))
    {
        return Vec::new();
    }
    vec![
        json!({"id": format!("{PROVISIONAL_PREFIX}drawer_convert"), "station": "workbench",
        "shape": ["PIP", "I I", "PIP"], "key": {"P": "plank", "I": "iron_ingot"},
        "output": {"item": "drawer_convert", "count": 1}}),
    ]
}
