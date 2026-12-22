//! 裂变燃料的暂定配方（待平衡）：铀从哪来、新燃料棒怎么做、冷却过的乏燃料怎么回收。
//!
//! - 世界里没有铀矿方块，铀和金一样从尾砂里离心出来，量更少；
//! - 一根新燃料棒要两根铀杆加一片铁板；
//! - 乏燃料先在水池里泡凉才能回收。九根（一件组件）能收回十二根铀杆，新做九根要十八根，
//!   所以走完整个循环，燃料只需补三分之一的铀。在干式贮存场里放完余热的陈化燃料棒收回的一样多。

use serde_json::{json, Value};

use super::balance::{energy_for, energy_for_time, station_balance, PROVISIONAL_PREFIX};

type Parts = &'static [(&'static str, u32)];

/// `(工位, 投料, 产出, 件数, 工时毫秒)`。
const RECIPES: &[(&str, Parts, &str, u32, u64)] = &[
    (
        "centrifuge_t2",
        &[("tailings", 12)],
        "ingot_uranium",
        1,
        12_000,
    ),
    (
        "assembler",
        &[("rod_uranium", 2), ("iron_plate", 1)],
        "fission_rod_fresh",
        1,
        6_000,
    ),
    (
        "centrifuge_t2",
        &[("fission_rod_cooled", 9)],
        "rod_uranium",
        12,
        18_000,
    ),
    (
        "centrifuge_t2",
        &[("fission_rod_aged", 9)],
        "rod_uranium",
        12,
        18_000,
    ),
];

/// 可接入的燃料配方。`exists` 判断物品键是否已登记，缺料的跳过。
pub fn fuel_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    RECIPES
        .iter()
        .filter(|(_, parts, out, ..)| exists(out) && parts.iter().all(|(key, _)| exists(key)))
        .map(|&(station, parts, out, count, time_ms)| {
            let energy = station_balance(station)
                .map_or(energy_for_time(time_ms), |b| energy_for(b, time_ms));
            let inputs: Vec<Value> = parts
                .iter()
                .map(|(item, count)| json!({"item": item, "count": count}))
                .collect();
            // 两种燃料棒收回同一种铀杆，编号用投料区分。
            json!({"id": format!("{PROVISIONAL_PREFIX}fuel_{}_to_{out}_{station}", parts[0].0),
                "station": station,
                "output": {"item": out, "count": count},
                "inputs": inputs,
                "time_ms": time_ms, "energy": energy})
        })
        .collect()
}
