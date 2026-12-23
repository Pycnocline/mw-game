//! 织物装备分片里物品表要知道的两件事：哪几件工装能穿，矿晶怎么粉碎。
//!
//! 护甲数值为暂定（分片只给了部位与模块位）。粉碎出粉份数取自
//! `magic_fiber_weaving_equipment` 分片的 `crush_powder`（3，普通矿石出 2）。

use crate::shard_items::{energy_for, station_balance, PROVISIONAL_PREFIX};
use mw_items::Catalog;
use serde_json::{json, Value};

/// 能穿的工装：物品键、部位、护甲值、耐久。
const WORN: [(&str, &str, u32, u32); 2] = [
    ("work_jacket_t1", "chest", 2, 80),
    ("work_hood_t1", "head", 1, 55),
];

/// 矿晶与它碎出的粉。
const CRUSHED: [(&str, &str); 8] = [
    ("ore_cluster_iron", "iron_dust"),
    ("ore_cluster_copper", "copper_dust"),
    ("ore_cluster_tin", "powder_tin"),
    ("ore_cluster_zinc", "powder_zinc"),
    ("ore_cluster_nickel", "powder_nickel"),
    ("ore_cluster_gold", "powder_gold"),
    ("ore_cluster_lead", "powder_lead"),
    ("ore_cluster_silver", "powder_silver"),
];

const CRUSH_MS: u64 = 4000;
const POWDER: u32 = 3;

/// 给能穿的工装行补上护甲描述，并改成一格一件。
pub(crate) fn dress(key: &str, row: &mut Value) {
    if let Some((_, slot, defense, durability)) = WORN.iter().find(|w| w.0 == key) {
        row["max_stack"] = json!(1);
        row["armor"] = json!({"slot": slot, "defense": defense, "toughness": 0,
            "knockback_resistance_permille": 0, "max_durability": durability});
    }
}

/// 矿晶粉碎配方。表里还没有对应的粉（没装工业分片）时跳过那一条。
pub(crate) fn crush_recipes(catalog: &Catalog) -> Vec<Value> {
    let Some(balance) = station_balance("crusher") else {
        return Vec::new();
    };
    CRUSHED
        .iter()
        .filter(|(_, powder)| catalog.has_item(powder))
        .map(|(cluster, powder)| {
            json!({"id": format!("{PROVISIONAL_PREFIX}crush_{cluster}"), "station": "crusher",
                "output": {"item": powder, "count": POWDER},
                "inputs": [{"item": cluster, "count": 1}],
                "time_ms": CRUSH_MS, "energy": energy_for(balance, CRUSH_MS)})
        })
        .collect()
}
