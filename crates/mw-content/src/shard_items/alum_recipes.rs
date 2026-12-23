//! 铝厂的手工规则配方（暂定）：碱块由装配机拿石灰石和木炭烧制，供铝厂的溶出槽用。阳极用的焦炭
//! 主要靠钢铁厂的焦炉；没建钢铁厂时装配机能拿煤慢慢焖，不硬卡。

use serde_json::{json, Value};

use super::balance::PROVISIONAL_PREFIX;

/// 一次出的块数、工时（毫秒）与能耗。
const BATCH: u32 = 4;
const TIME_MS: u64 = 4000;
const ENERGY: u64 = 120;
/// 装配机焖焦炭：两份煤一份焦，比焦炉慢得多也费料。
const COKE_TIME_MS: u64 = 8000;

/// 碱块与焖焦炭的配方；缺任何一种料或成品的那条不给。
pub(super) fn alum_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let all = |keys: &[&str]| keys.iter().all(|k| exists(k));
    let mut out = Vec::new();
    if all(&["lye", "limestone", "charcoal"]) {
        out.push(
            json!({"id": format!("{PROVISIONAL_PREFIX}lye"), "station": "assembler",
            "output": {"item": "lye", "count": BATCH},
            "inputs": [{"item": "limestone", "count": 1}, {"item": "charcoal", "count": 1}],
            "time_ms": TIME_MS, "energy": ENERGY}),
        );
    }
    if all(&["coke", "coal"]) {
        out.push(
            json!({"id": format!("{PROVISIONAL_PREFIX}assembled_coke"), "station": "assembler",
            "output": {"item": "coke", "count": 1},
            "inputs": [{"item": "coal", "count": 2}],
            "time_ms": COKE_TIME_MS, "energy": ENERGY}),
        );
    }
    out
}
