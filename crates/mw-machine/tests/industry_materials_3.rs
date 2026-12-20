//! 3/9 玩法验收：分片覆盖、份额无损与机制接口；期望值由登记册说明列手工推出。

use mw_machine::industry_materials_3::*;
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
    let shard = content("shards/industry-materials-3/shard.json");
    let have: BTreeSet<String> = shard["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    let want: BTreeSet<String> = content("shard-plan.json")["industry-materials-3"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(want.len(), 30);
    assert_eq!(have.difference(&want).count(), 0);
    assert_eq!(want.difference(&have).count(), 0);
}

#[test]
fn ids_and_quarters_match_shard() {
    let shard = content("shards/industry-materials-3/shard.json");
    let mut seen = 0;
    for e in shard["entries"].as_array().unwrap() {
        let id = e["id"].as_str().unwrap();
        assert_eq!(e["provisional"], true);
        assert_eq!(
            e["fields"]["quarters"].as_u64(),
            Some(u64::from(quarters(id)))
        );
        if let Some(m) = fines_material(id) {
            assert_eq!(fines_id(m).as_deref(), Some(id));
            assert_eq!(
                e["fields"]["quarters"].as_u64(),
                Some(u64::from(FINES_QUARTERS))
            );
            assert_eq!(e["fields"]["material"].as_str(), Some(m));
            seen += 1;
        }
    }
    assert_eq!(seen, 30);
}

#[test]
fn recipes_conserve_share() {
    let shard = content("shards/industry-materials-3/shard.json");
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
fn four_fines_make_one_powder() {
    assert_eq!(combine(4), (1, 0));
    assert_eq!(combine(9), (2, 1));
    assert_eq!(combine(3), (0, 3));
    assert_eq!(combine(0), (0, 0));
}

#[test]
fn copper_fines_come_from_crushed_rod_and_wire() {
    let shard = content("shards/industry-materials-3/shard.json");
    let e = entry(&shard, "base:fines_copper");
    let recipes = e["fields"]["recipes"].as_array().unwrap();
    assert_eq!(recipes.len(), 2);
    for r in recipes {
        // 1 杆或 1 线 = 2 个四分之一份 = 2 碎粉。
        assert_eq!(r["outputs"][0][1], 2);
        assert_eq!(r["machine"], "base:crusher");
    }
    assert!(entry(&shard, "base:fines_coal")["fields"]
        .get("recipes")
        .is_none());
}
