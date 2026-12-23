//! 漏了合成配方的工位机器和小料（暂定，待平衡）。

use serde_json::{json, Value};

use super::balance::PROVISIONAL_PREFIX;

const TIME_MS: u64 = 4000;
const ENERGY: u64 = 80;

/// `(产出, 件数, 配料)`。
type Row = (&'static str, u32, &'static [(&'static str, u32)]);

/// 都在装配机做。
const ROWS: [Row; 6] = [
    ("centrifuge_t1", 1, &[("casing_t1", 2), ("iron_plate", 4)]),
    ("sawmill_t1", 1, &[("casing_t1", 1), ("iron_plate", 4)]),
    ("drying_rack", 1, &[("log", 4)]),
    ("spinner", 1, &[("log", 4), ("iron_plate", 1)]),
    ("loom", 1, &[("log", 6), ("iron_plate", 2)]),
    ("sponge", 1, &[("cloth", 4)]),
];

/// 逐条给出；缺任何一样料或产物没登记的那一条跳过。
pub(super) fn station_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    ROWS.iter()
        .filter(|(out, _, inputs)| exists(out) && inputs.iter().all(|i| exists(i.0)))
        .map(|&(item, count, inputs)| {
            let inputs: Vec<_> = inputs
                .iter()
                .map(|&(item, count)| json!({"item": item, "count": count}))
                .collect();
            json!({"id": format!("{PROVISIONAL_PREFIX}station_{item}"), "station": "assembler",
                "output": {"item": item, "count": count},
                "inputs": inputs, "time_ms": TIME_MS, "energy": ENERGY})
        })
        .collect()
}
