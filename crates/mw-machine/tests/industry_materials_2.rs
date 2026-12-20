//! 2/9 玩法验收：分片覆盖、份额无损与机制接口；期望值由登记册说明列手工推出。

use mw_machine::industry_materials_2::*;
use std::collections::BTreeSet;
use std::path::PathBuf;

fn content(rel: &str) -> serde_json::Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../mw-content/data")
        .join(rel);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry<'a>(shard: &'a serde_json::Value, id: &str) -> &'a serde_json::Value {
    shard["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("缺少 {id}"))
}

/// 独立于被测实现的形态份额表（四分之一份）。
fn quarters(id: &str) -> u32 {
    match id.strip_prefix("base:").unwrap().split('_').next().unwrap() {
        "powder" | "ingot" | "boule" | "plate" | "slice" => 4,
        "fines" => 1,
        "rod" | "wire" => 2,
        "tube" => 8,
        "gear" => 12,
        other => panic!("未知形态 {other}"),
    }
}

#[test]
fn shard_ids_equal_plan() {
    let shard = content("shards/industry-materials-2/shard.json");
    let have: BTreeSet<String> = shard["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    let want: BTreeSet<String> = content("shard-plan.json")["industry-materials-2"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(want.len(), 31);
    assert_eq!(have.difference(&want).count(), 0);
    assert_eq!(want.difference(&have).count(), 0);
}

#[test]
fn ids_and_quarters_match_shard() {
    let shard = content("shards/industry-materials-2/shard.json");
    let mut seen = 0;
    for e in shard["entries"].as_array().unwrap() {
        let id = e["id"].as_str().unwrap();
        assert_eq!(e["provisional"], true);
        assert_eq!(
            e["fields"]["quarters"].as_u64(),
            Some(u64::from(quarters(id)))
        );
        if let Some(m) = powder_material(id) {
            assert_eq!(powder_id(m).as_deref(), Some(id));
            assert_eq!(
                e["fields"]["quarters"].as_u64(),
                Some(u64::from(POWDER_QUARTERS))
            );
            assert_eq!(e["fields"]["material"].as_str(), Some(m));
            seen += 1;
        }
    }
    assert_eq!(seen, 31);
}

#[test]
fn recipes_conserve_share() {
    let shard = content("shards/industry-materials-2/shard.json");
    for e in shard["entries"].as_array().unwrap() {
        let Some(recipes) = e["fields"].get("recipes") else {
            continue;
        };
        for r in recipes.as_array().unwrap() {
            let total = |side: &str| -> u32 {
                r[side]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| quarters(p[0].as_str().unwrap()) * p[1].as_u64().unwrap() as u32)
                    .sum()
            };
            assert_eq!(total("inputs"), total("outputs"), "{} 份额不守恒", e["id"]);
        }
    }
}

#[test]
fn whole_powder_counts_full_shares() {
    // 1 锭 = 4 个四分之一份 = 1 粉；1 齿轮 = 12 = 3 粉；10 个四分之一份 = 2 粉余 2。
    assert_eq!(whole_powder(4), 1);
    assert_eq!(whole_powder(12), 3);
    assert_eq!(whole_powder(10), 2);
    assert_eq!(whole_powder(3), 0);
}

#[test]
fn copper_powder_recipes_conserve_share() {
    let shard = content("shards/industry-materials-2/shard.json");
    let e = entry(&shard, "base:powder_copper");
    let recipes = e["fields"]["recipes"].as_array().unwrap();
    // 铜有锭、板、齿轮、管、碎粉五个来源。
    assert_eq!(recipes.len(), 5);
    let from_gear = recipes
        .iter()
        .find(|r| r["inputs"][0][0] == "base:gear_copper")
        .unwrap();
    assert_eq!(from_gear["outputs"][0][1], 3);
    let from_fines = recipes
        .iter()
        .find(|r| r["inputs"][0][0] == "base:fines_copper")
        .unwrap();
    assert_eq!(from_fines["inputs"][0][1], 4);
    assert!(from_fines["machine"].is_null());
}
