//! 分片配方写成配方行：徒手配方摊进合成格，其余按加工配方写。

use super::HAND_STATION;
use serde_json::{json, Value};

/// 一条分片配方的配方行。徒手配方若写成加工配方，玩家无处可做。
pub(super) fn row(
    id: &str,
    station: &str,
    inputs: &[(String, u64)],
    out: &(String, u64),
    time: u64,
    energy: u64,
) -> Value {
    let output = json!({"item": out.0, "count": out.1});
    if let Some((station, list)) = by_hand(station, inputs) {
        return json!({"id": id, "station": station, "output": output, "shapeless": list});
    }
    let ins: Vec<Value> = inputs
        .iter()
        .map(|(k, n)| json!({"item": k, "count": n}))
        .collect();
    json!({"id": id, "station": station, "output": output,
           "inputs": ins, "time_ms": time, "energy": energy})
}

/// 徒手配方摊成一格一件的无序配方：四件以内随身就能做，九件以内用工作台。
fn by_hand(station: &str, inputs: &[(String, u64)]) -> Option<(&'static str, Vec<String>)> {
    let total: u64 = inputs.iter().map(|(_, n)| n).sum();
    if station != HAND_STATION || total > 9 {
        return None;
    }
    let list = inputs
        .iter()
        .flat_map(|(k, n)| (0..*n).map(move |_| k.clone()))
        .collect();
    Some((if total > 4 { "workbench" } else { HAND_STATION }, list))
}
