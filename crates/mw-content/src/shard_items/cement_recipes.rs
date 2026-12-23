//! 水泥的手工用处（暂定）：装配机拿一份水泥配沙和碎石出混凝土，比不用水泥省一半多沙石。
//! 只建了小车间、没摆预制件成型台时，水泥在这里用掉。

use serde_json::{json, Value};

use super::balance::PROVISIONAL_PREFIX;

const TIME_MS: u64 = 4000;
const ENERGY: u64 = 120;

/// 缺任何一种料或成品就不给。
pub(super) fn cement_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let all = ["cement", "sand", "cobble", "concrete"];
    if !all.iter().all(|k| exists(k)) {
        return Vec::new();
    }
    vec![
        json!({"id": format!("{PROVISIONAL_PREFIX}cement_concrete"), "station": "assembler",
        "output": {"item": "concrete", "count": 8},
        "inputs": [{"item": "cement", "count": 1}, {"item": "sand", "count": 1},
                   {"item": "cobble", "count": 1}],
        "time_ms": TIME_MS, "energy": ENERGY}),
    ]
}
