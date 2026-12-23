//! 合金炉的暂定机器配方（待平衡、待设计）。
//!
//! 分片 `industry-cls-machine-later` 只说“两三种原料按声明比例整批混合，投入份额等于产出份额”，
//! 分片 `industry-cls-material-later` 只给出合金的成分，比例是 `null`。这里按质量守恒给每种合金
//! 落一条暂定配方：投入锭数等于产出锭数，不损耗。铜、铁用旧表的锭，其余用分片物品 `ingot_*`。
//! 钢的配料没有声明（需要碳的比例），由钢铁厂出钢；不锈钢按暂定的钢、铬、镍配。编号带 `shardm_alloy_` 前缀。

use serde_json::{json, Value};

use super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX};

/// 合金炉工位名：同系列各档共用一份配方，取最低一档的物品键。
pub const ALLOYER_STATION: &str = "alloyer_t1";

/// 铸造控制器工位名：熔化与铸造在化工表，合金在这里，同一座结构三种工艺。
pub const FOUNDRY_STATION: &str = "foundry_controller_t3";

/// 一条暂定合金配方：编号尾、投入、产出、工时（毫秒）。
struct Alloy {
    tail: &'static str,
    inputs: &'static [(&'static str, u32)],
    output: (&'static str, u32),
    time_ms: u64,
}

const ALLOYS: &[Alloy] = &[
    Alloy {
        tail: "bronze",
        inputs: &[("copper_ingot", 3), ("ingot_tin", 1)],
        output: ("ingot_bronze", 4),
        time_ms: 4000,
    },
    Alloy {
        tail: "brass",
        inputs: &[("copper_ingot", 3), ("ingot_zinc", 1)],
        output: ("ingot_brass", 4),
        time_ms: 4000,
    },
    Alloy {
        tail: "electrum",
        inputs: &[("ingot_gold", 1), ("ingot_silver", 1)],
        output: ("ingot_electrum", 2),
        time_ms: 4000,
    },
    Alloy {
        tail: "nichrome",
        inputs: &[("ingot_nickel", 4), ("ingot_chromium", 1)],
        output: ("ingot_nichrome", 5),
        time_ms: 5000,
    },
    Alloy {
        tail: "stainless",
        inputs: &[
            ("ingot_steel", 3),
            ("ingot_chromium", 1),
            ("ingot_nickel", 1),
        ],
        output: ("ingot_stainless", 5),
        time_ms: 5000,
    },
    Alloy {
        tail: "solder",
        inputs: &[("ingot_tin", 1), ("ingot_lead", 1)],
        output: ("ingot_solder", 2),
        time_ms: 3000,
    },
];

/// 可接入的合金配方，合金炉与铸造控制器各一份。`exists` 判断物品键是否已登记，缺料的配方跳过。
pub fn alloy_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let mut out = Vec::new();
    for (station, infix) in [(ALLOYER_STATION, ""), (FOUNDRY_STATION, "foundry_")] {
        let Some(b) = station_balance(station) else {
            continue;
        };
        for a in ALLOYS
            .iter()
            .filter(|a| exists(a.output.0) && a.inputs.iter().all(|(k, _)| exists(k)))
        {
            let inputs: Vec<Value> = a
                .inputs
                .iter()
                .map(|(k, n)| json!({"item": k, "count": n}))
                .collect();
            out.push(
                json!({"id": format!("{PROVISIONAL_PREFIX}{infix}alloy_{}", a.tail),
                "station": station,
                "output": {"item": a.output.0, "count": a.output.1},
                "inputs": inputs, "time_ms": a.time_ms, "energy": energy_for(b, a.time_ms)}),
            );
        }
    }
    out
}
