//! 首台燃料发电机的来源（待平衡）：从蒸汽时代起，要用黄铜板。
//!
//! 在那之前机器由水车、风车经传动轴带动；炼黄铜的一档合金炉也能这样带动，不会互相卡住。
//! 没有黄铜的精简内容仍用机器包自带的铁制配方。

use mw_items::{Catalog, DataError};
use serde_json::json;

use super::super::balance::PROVISIONAL_PREFIX;

/// 机器包自带的铁制配方：工作台与装配机各一条。
const IRON: [&str; 2] = ["generator", "asm_generator"];
/// 装配机做一台的工时（毫秒）与能耗，与原配方相同。
const TIME_MS: u64 = 6000;
const ENERGY: u64 = 120;

pub(super) fn wait_for_brass(
    catalog: &mut Catalog,
    exists: &impl Fn(&str) -> bool,
) -> Result<(), DataError> {
    const NEEDED: [&str; 5] = ["plate_brass", "furnace", "wire", "circuit", "generator"];
    if !NEEDED.iter().all(|k| exists(k)) {
        return Ok(());
    }
    for id in IRON {
        catalog.drop_recipe(id);
    }
    let by_hand = json!({"id": format!("{PROVISIONAL_PREFIX}generator"), "station": "workbench",
        "shape": ["BBB", "IFI", "WWW"],
        "key": {"B": "plate_brass", "I": "iron_ingot", "F": "furnace", "W": "wire"},
        "output": {"item": "generator", "count": 1}});
    let assembled = json!({"id": format!("{PROVISIONAL_PREFIX}asm_generator"),
        "station": "assembler", "output": {"item": "generator", "count": 1},
        "inputs": [{"item": "plate_brass", "count": 3}, {"item": "furnace", "count": 1},
            {"item": "wire", "count": 4}, {"item": "circuit", "count": 1}],
        "time_ms": TIME_MS, "energy": ENERGY});
    catalog.append(
        r#"{"items":[]}"#,
        &json!({"recipes": [by_hand, assembled]}).to_string(),
    )
}
