//! 7/9 玩法验收：分片覆盖、份额无损与机制接口；期望值由登记册说明列手工推出。

use mw_machine::industry_materials_7::*;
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
    let shard = content("shards/industry-materials-7/shard.json");
    let have: BTreeSet<String> = shard["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    let want: BTreeSet<String> = content("shard-plan.json")["industry-materials-7"]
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
    let shard = content("shards/industry-materials-7/shard.json");
    let mut seen = 0;
    for e in shard["entries"].as_array().unwrap() {
        let id = e["id"].as_str().unwrap();
        assert_eq!(e["provisional"], false);
        assert_eq!(
            e["fields"]["quarters"].as_u64(),
            Some(u64::from(quarters(id)))
        );
        if let Some(m) = gear_material(id) {
            assert_eq!(gear_id(m).as_deref(), Some(id));
            assert_eq!(
                e["fields"]["quarters"].as_u64(),
                Some(u64::from(GEAR_QUARTERS))
            );
            assert_eq!(e["fields"]["material"].as_str(), Some(m));
            seen += 1;
        }
        if let Some(m) = tube_material(id) {
            assert_eq!(tube_id(m).as_deref(), Some(id));
            assert_eq!(
                e["fields"]["quarters"].as_u64(),
                Some(u64::from(TUBE_QUARTERS))
            );
            assert_eq!(e["fields"]["material"].as_str(), Some(m));
            seen += 1;
        }
    }
    assert_eq!(seen, 45);
}

#[test]
fn recipes_conserve_share() {
    let shard = content("shards/industry-materials-7/shard.json");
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
fn former_batches() {
    assert_eq!(gears_from(7), (2, 1));
    assert_eq!(gears_from(2), (0, 2));
    assert_eq!(tubes_from(7), (3, 1));
    assert_eq!(tubes_from(1), (0, 1));
    // 6 锭 = 24 个四分之一份 = 2 齿轮（24）；6 锭 = 3 管（24）。
    assert_eq!(gears_from(6).0 * GEAR_QUARTERS, 24);
    assert_eq!(tubes_from(6).0 * TUBE_QUARTERS, 24);
}

#[test]
fn copper_gear_and_tube_in_shard() {
    let shard = content("shards/industry-materials-7/shard.json");
    let g = &entry(&shard, "base:gear_copper")["fields"]["recipes"][0];
    assert_eq!(
        (g["inputs"][0][1].as_u64(), g["outputs"][0][1].as_u64()),
        (Some(3), Some(1))
    );
    assert_eq!(g["machine"], "base:former_t1");
    let t = &entry(&shard, "base:tube_copper")["fields"]["recipes"][0];
    assert_eq!(
        (t["inputs"][0][1].as_u64(), t["outputs"][0][1].as_u64()),
        (Some(2), Some(1))
    );
    assert!(entry(&shard, "base:tube_plastic")["fields"]
        .get("recipes")
        .is_none());
}
