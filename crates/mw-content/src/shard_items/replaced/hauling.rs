//! 物品管、传送带、机械臂与采石机的来源（待平衡）：半自动从蒸汽时代起，基础件要用黄铜板。
//!
//! 在那之前靠漏斗给单台机器喂料、接成品。物品管各档跟着主金属走：前三档黄铜，接着两档铝，
//! 最后三档钛，末两档另加控制件。缺任何一种材料的精简内容仍用机器包自带的铜铁配方。

use mw_items::{Catalog, DataError};
use serde_json::{json, Map, Value};

use super::super::balance::PROVISIONAL_PREFIX;

/// 产物、件数与摆法；撤下的旧配方编号与产物同名。
type Entry = (&'static str, u32, &'static [&'static str]);

/// 摆法里的字母。
const KEY: [(&str, &str); 15] = [
    ("B", "plate_brass"),
    ("A", "plate_aluminum"),
    ("T", "plate_titanium"),
    ("C", "circuit"),
    ("I", "iron_ingot"),
    ("W", "plank"),
    ("S", "drive_shaft"),
    ("L", "linkage"),
    ("0", "pipe"),
    ("1", "pipe_t1"),
    ("2", "pipe_t2"),
    ("3", "pipe_t3"),
    ("4", "pipe_t4"),
    ("5", "pipe_t5"),
    ("6", "pipe_t6"),
];
const PARTS: [Entry; 11] = [
    ("pipe", 6, &["BBB"]),
    ("pipe_t1", 1, &["0B"]),
    ("pipe_t2", 1, &["B1B"]),
    ("pipe_t3", 1, &["A2A"]),
    ("pipe_t4", 1, &["A3A", " A "]),
    ("pipe_t5", 1, &["T4T", " T "]),
    ("pipe_t6", 1, &["TCT", "T5T"]),
    ("pipe_t7", 1, &["TCT", "T6T", "TC "]),
    ("conveyor", 6, &["WWW", "BSB"]),
    ("robot_arm", 1, &["BBL", " S ", "IBI"]),
    ("quarry", 1, &["BSB", "ILI", "I I"]),
];

pub(super) fn wait_for_brass(
    catalog: &mut Catalog,
    exists: &impl Fn(&str) -> bool,
) -> Result<(), DataError> {
    let ready = PARTS.iter().all(|(item, ..)| exists(item)) && KEY.iter().all(|(_, k)| exists(k));
    if !ready {
        return Ok(());
    }
    let recipes: Vec<Value> = PARTS
        .iter()
        .map(|(item, count, shape)| {
            catalog.drop_recipe(item);
            let used = |c: &str| shape.iter().any(|row| row.contains(c));
            let key: Map<String, Value> = KEY
                .iter()
                .filter(|(c, _)| used(c))
                .map(|(c, k)| ((*c).to_owned(), json!(k)))
                .collect();
            json!({"id": format!("{PROVISIONAL_PREFIX}{item}"), "station": "workbench",
                "shape": shape, "key": key, "output": {"item": item, "count": count}})
        })
        .collect();
    catalog.append(
        r#"{"items":[]}"#,
        &json!({ "recipes": recipes }).to_string(),
    )
}
