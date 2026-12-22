//! 终局分档提量：三件终局核心的单件总原料落在设定的量级上，按矿石块数累加配方表。

use mw_content::endgame_recipes::endgame_recipes;
use serde_json::Value;
use std::collections::BTreeMap;

/// 一颗致密核折合多少块矿：吃 10000 锭；铁、铜一块矿熔出 1.5 锭，锡、锌、镍一比一。
const CORE_ORE: [(&str, u64); 5] = [
    ("dense_core_iron", 6_667),
    ("dense_core_copper", 6_667),
    ("dense_core_tin", 10_000),
    ("dense_core_zinc", 10_000),
    ("dense_core_nickel", 10_000),
];

fn ores(recipes: &BTreeMap<String, Vec<(String, u64)>>, key: &str) -> u64 {
    if let Some(&(_, n)) = CORE_ORE.iter().find(|(k, _)| *k == key) {
        return n;
    }
    let inputs = recipes.get(key).unwrap_or_else(|| panic!("缺配方：{key}"));
    inputs.iter().map(|(k, n)| ores(recipes, k) * n).sum()
}

#[test]
fn the_three_endgame_cores_cost_a_hundred_million_to_ten_billion() {
    let text = |v: &Value| v.as_str().unwrap().to_owned();
    let recipes: BTreeMap<_, _> = endgame_recipes()
        .unwrap()
        .iter()
        .map(|r| {
            let inputs = r["inputs"].as_array().unwrap().iter();
            let inputs = inputs.map(|s| (text(&s["item"]), s["count"].as_u64().unwrap()));
            (text(&r["output"]["item"]), inputs.collect())
        })
        .collect();
    // 钻机、并行熔炉与机壳必须能合成。
    for key in [
        "bulk_drill_t1",
        "bulk_drill_t3",
        "bulk_furnace_t1",
        "bulk_furnace_casing",
    ] {
        assert!(recipes.contains_key(key), "缺配方：{key}");
    }
    for (key, want) in [
        ("vault_core", 100_000_000),
        ("resolver_controller_t7", 1_000_000_000),
        ("star_forge_core_controller", 10_000_000_000_u64),
    ] {
        let got = ores(&recipes, key);
        assert!(
            got >= want * 9 / 10 && got <= want * 11 / 10,
            "{key}：{got}"
        );
    }
}
