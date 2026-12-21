//! 蜂巢离心机（一档）的暂定机器配方（待平衡）。
//!
//! 分片 `bio-cls-comb-later` 给每种蜂巢一条离心配方：一个蜂巢出一种主产物和（多数）一份蜂蜡，
//! 数量按四分之一份单位给出，工时与功率分片没有声明，用 [`STATION_BALANCE`] 的暂定值。
//! 配方直接从分片读取，不在这里抄一遍。物品配方只有一个产出，第二产出由 [`comb_byproducts`] 并入机器配方；
//! 产出里有流体（如蜜酒基液）的配方，现有物品配方出不了流体，暂跳过。编号带 `shardm_comb_` 前缀。

use serde_json::{json, Value};

use super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX};
use super::groups::INDUSTRY_GROUPS;
use super::item_key;
use crate::shard::load_shard;

/// 蜂巢离心机工位名（一档）。
pub const COMB_STATION: &str = "centrifuge_t1";
const GROUP: &str = "bio-cls-comb-later";

/// 一条蜂巢配方：蜂巢键、主产出与第二产出（键与数量）。
struct Comb {
    id: String,
    comb: String,
    main: (String, u32),
    side: Option<(String, u32)>,
}

fn pair(v: &Value) -> Option<(String, u32)> {
    let p = v.as_array().filter(|p| p.len() == 2)?;
    Some((
        item_key(p[0].as_str()?).to_owned(),
        u32::try_from(p[1].as_u64()?).ok()?,
    ))
}

fn read(exists: &impl Fn(&str) -> bool) -> Vec<Comb> {
    let Some(g) = INDUSTRY_GROUPS.iter().find(|g| g.name == GROUP) else {
        return Vec::new();
    };
    let shard = load_shard(g.json).expect("内置分片应能解析");
    let mut out = Vec::new();
    for e in &shard.entries {
        let Some(list) = e.fields.get("recipes").and_then(Value::as_array) else {
            continue;
        };
        for r in list.iter().filter(|r| r["machine"] == "base:centrifuge_t1") {
            let outs: Vec<_> = r["outputs"]
                .as_array()
                .map(|a| a.iter().filter_map(pair).collect())
                .unwrap_or_default();
            let comb = item_key(&e.id).to_owned();
            // 全部产出都要已登记（流体、未登记物品的配方整条跳过）。
            if outs.is_empty()
                || outs.len() > 2
                || !outs.iter().all(|o| exists(&o.0))
                || !exists(&comb)
            {
                continue;
            }
            out.push(Comb {
                id: format!(
                    "{PROVISIONAL_PREFIX}comb_{}",
                    comb.trim_start_matches("comb_")
                ),
                comb,
                main: outs[0].clone(),
                side: outs.get(1).cloned(),
            });
        }
    }
    out
}

/// 蜂巢离心配方。`exists` 判断物品键是否已登记，产出缺失的配方跳过。
pub fn comb_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let Some(b) = station_balance(COMB_STATION) else {
        return Vec::new();
    };
    read(exists)
        .into_iter()
        .map(|c| {
            json!({"id": c.id, "station": COMB_STATION,
            "output": {"item": c.main.0, "count": c.main.1},
            "inputs": [{"item": c.comb, "count": 1}],
            "time_ms": b.default_ms, "energy": energy_for(b, b.default_ms)})
        })
        .collect()
}

/// 蜂巢离心配方的第二产出：`(配方编号, 物品键, 数量)`。与 [`comb_recipes`] 同源。
pub fn comb_byproducts(exists: &impl Fn(&str) -> bool) -> Vec<(String, String, u32)> {
    read(exists)
        .into_iter()
        .filter_map(|c| c.side.map(|s| (c.id, s.0, s.1)))
        .collect()
}
