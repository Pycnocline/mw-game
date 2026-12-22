//! 电池厂的进料和成品去处（待平衡）。
//!
//! 石墨粉、隔膜各有两条路：炼焦和塑料是快的，煤粉和布是上游没建起来时的慢路。
//! 锂盐从黏土里离心分出。厂里出的二级电池组装成二级储能柜。编号带 `shardm_` 前缀。

use serde_json::{json, Value};

use super::balance::PROVISIONAL_PREFIX;

/// 工时（毫秒）与能耗；一档压碎机固定每秒 20，所以是 80。
const TIME_MS: u64 = 4000;
const ENERGY: u64 = 80;

/// 编号后缀、工位、产物与件数、配料。
type Row = (
    &'static str,
    &'static str,
    (&'static str, u32),
    &'static [(&'static str, u32)],
);

const ROWS: [Row; 6] = [
    (
        "lithium_salt",
        "centrifuge_t2",
        ("lithium_salt", 1),
        &[("clay", 4)],
    ),
    (
        "graphite_coke",
        "crusher",
        ("graphite_powder", 2),
        &[("coke", 1)],
    ),
    (
        "graphite_coal",
        "assembler",
        ("graphite_powder", 1),
        &[("powder_coal", 4)],
    ),
    (
        "separator_plastic",
        "assembler",
        ("separator_film", 4),
        &[("plate_plastic", 1)],
    ),
    (
        "separator_cloth",
        "assembler",
        ("separator_film", 1),
        &[("cloth", 2)],
    ),
    (
        "cabinet_from_packs",
        "assembler",
        ("battery_t2", 1),
        &[("battery_pack_t2", 8), ("plate_steel", 4)],
    ),
];

/// 逐条给出；缺任何一样料或产物没登记的那一条跳过。
pub(super) fn cell_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    ROWS.iter()
        .filter(|(_, _, out, inputs)| exists(out.0) && inputs.iter().all(|i| exists(i.0)))
        .map(|&(key, station, (item, count), inputs)| {
            let inputs: Vec<_> = inputs
                .iter()
                .map(|&(item, count)| json!({"item": item, "count": count}))
                .collect();
            json!({"id": format!("{PROVISIONAL_PREFIX}{key}"), "station": station,
                "output": {"item": item, "count": count},
                "inputs": inputs, "time_ms": TIME_MS, "energy": ENERGY})
        })
        .collect()
}
