//! 4/9 玩法验收：分片覆盖、份额无损与机制接口；期望值由登记册说明列手工推出。

use mw_machine::industry_materials_4::*;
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
    let shard = content("shards/industry-materials-4/shard.json");
    let have: BTreeSet<String> = shard["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    let want: BTreeSet<String> = content("shard-plan.json")["industry-materials-4"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(want.len(), 24);
    assert_eq!(have.difference(&want).count(), 0);
    assert_eq!(want.difference(&have).count(), 0);
}

#[test]
fn ids_and_quarters_match_shard() {
    let shard = content("shards/industry-materials-4/shard.json");
    let mut seen = 0;
    for e in shard["entries"].as_array().unwrap() {
        let id = e["id"].as_str().unwrap();
        assert_eq!(e["provisional"], false);
        assert_eq!(
            e["fields"]["quarters"].as_u64(),
            Some(u64::from(quarters(id)))
        );
        if let Some(m) = ingot_material(id) {
            assert_eq!(ingot_id(m).as_deref(), Some(id));
            assert_eq!(
                e["fields"]["quarters"].as_u64(),
                Some(u64::from(INGOT_QUARTERS))
            );
            assert_eq!(e["fields"]["material"].as_str(), Some(m));
            seen += 1;
        }
    }
    assert_eq!(seen, 24);
}

#[test]
fn recipes_conserve_share() {
    let shard = content("shards/industry-materials-4/shard.json");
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
fn crystals_are_boules() {
    assert_eq!(ingot_id("copper").as_deref(), Some("base:ingot_copper"));
    assert_eq!(ingot_id("silicon").as_deref(), Some("base:boule_silicon"));
    assert_eq!(ingot_id("quartz").as_deref(), Some("base:boule_quartz"));
    assert_eq!(ingot_id("glass").as_deref(), Some("base:boule_glass"));
    assert_eq!(ingot_id("coal"), None);
    assert!(is_crystal("silicon") && !is_crystal("steel"));
    assert_eq!(ingot_material("base:boule_glass"), Some("glass"));
    assert_eq!(ingot_material("base:ingot_glass"), None);
}

#[test]
fn ingot_holds_one_share() {
    // 1 锭 = 1 份 = 4 个四分之一份；3 锭 = 12。
    assert_eq!(quarters_of(3), 12);
    assert_eq!(quarters_of(0), 0);
    assert_eq!(quarters_of(u32::MAX), 4 * u64::from(u32::MAX));
}

#[test]
fn ingot_entries_have_no_recipes_yet() {
    // 熔炼配方登记册未给，分片不写。
    let shard = content("shards/industry-materials-4/shard.json");
    assert!(entry(&shard, "base:ingot_copper")["fields"]
        .get("recipes")
        .is_none());
    assert_eq!(entry(&shard, "base:boule_silicon")["fields"]["quarters"], 4);
}
