//! 6/9 玩法验收：分片覆盖、份额无损与机制接口；期望值由登记册说明列手工推出。

use mw_machine::industry_materials_6::*;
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
    let shard = content("shards/industry-materials-6/shard.json");
    let have: BTreeSet<String> = shard["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    let want: BTreeSet<String> = content("shard-plan.json")["industry-materials-6"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(want.len(), 45);
    assert_eq!(have.difference(&want).count(), 0);
    assert_eq!(want.difference(&have).count(), 0);
}

#[test]
fn ids_and_quarters_match_shard() {
    let shard = content("shards/industry-materials-6/shard.json");
    let mut seen = 0;
    for e in shard["entries"].as_array().unwrap() {
        let id = e["id"].as_str().unwrap();
        assert_eq!(e["provisional"], false);
        assert_eq!(
            e["fields"]["quarters"].as_u64(),
            Some(u64::from(quarters(id)))
        );
        if let Some(m) = rod_material(id) {
            assert_eq!(rod_id(m).as_deref(), Some(id));
            assert_eq!(
                e["fields"]["quarters"].as_u64(),
                Some(u64::from(ROD_QUARTERS))
            );
            assert_eq!(e["fields"]["material"].as_str(), Some(m));
            seen += 1;
        }
        if let Some(m) = wire_material(id) {
            assert_eq!(wire_id(m).as_deref(), Some(id));
            assert_eq!(
                e["fields"]["quarters"].as_u64(),
                Some(u64::from(WIRE_QUARTERS))
            );
            assert_eq!(e["fields"]["material"].as_str(), Some(m));
            seen += 1;
        }
    }
    assert_eq!(seen, 45);
}

#[test]
fn recipes_conserve_share() {
    let shard = content("shards/industry-materials-6/shard.json");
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
fn lathe_doubles_and_drawer_keeps_count() {
    assert_eq!(lathe(5), Some(10));
    assert_eq!(lathe(u32::MAX), None);
    assert_eq!(draw(10), 10);
    // 5 锭 = 20 个四分之一份；10 杆 = 20；10 线 = 20。
    assert_eq!(lathe(5).unwrap() * ROD_QUARTERS, 5 * 4);
    assert_eq!(draw(10) * WIRE_QUARTERS, 5 * 4);
}

#[test]
fn rod_and_wire_material_sets() {
    assert_eq!(ROD_MATERIALS.len(), 24);
    assert_eq!(WIRE_MATERIALS.len(), 21);
    assert_eq!(rod_id("silicon").as_deref(), Some("base:rod_silicon"));
    assert_eq!(wire_id("silicon"), None);
    assert_eq!(wire_material("base:wire_copper"), Some("copper"));
}

#[test]
fn copper_chain_in_shard() {
    let shard = content("shards/industry-materials-6/shard.json");
    let rod = &entry(&shard, "base:rod_copper")["fields"]["recipes"][0];
    assert_eq!(
        (rod["inputs"][0][1].as_u64(), rod["outputs"][0][1].as_u64()),
        (Some(1), Some(2))
    );
    assert_eq!(rod["machine"], "base:lathe_t1");
    let wire = &entry(&shard, "base:wire_copper")["fields"]["recipes"][0];
    assert_eq!(wire["inputs"][0][0], "base:rod_copper");
    assert_eq!(
        (
            wire["inputs"][0][1].as_u64(),
            wire["outputs"][0][1].as_u64()
        ),
        (Some(1), Some(1))
    );
    assert_eq!(wire["machine"], "base:wire_drawer_t1");
    let glass = &entry(&shard, "base:rod_glass")["fields"]["recipes"][0];
    assert_eq!(glass["inputs"][0][0], "base:boule_glass");
}
