//! 纺织装备与矿晶玩法验收：读分片，驱动 `magic_fiber_weaving_equipment`。
//! 期望值取自 Issue 说明列（8 匹布、矿石加刚 4、3 份矿粉、2 个模块位）并手工推导。

use mw_gear::magic_fiber_weaving_equipment::*;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/magic-fiber-weaving-equipment/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    let s = shard();
    let found = s["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id);
    found.unwrap().clone()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["magic-fiber-weaving-equipment"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    let got: BTreeSet<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(want.len(), 20);
    assert_eq!(got, want);
}

#[test]
fn eight_cloth_make_one_jacket() {
    let mut cloth = 20;
    let g = sew(Garment::Jacket, 1, &mut cloth).unwrap();
    assert_eq!((cloth, g.garment, g.tier), (12, Garment::Jacket, 1));
    assert_eq!(cloth_needed(Garment::Jacket, 2), Some(8));
    let mut few = 7;
    assert_eq!(
        sew(Garment::Jacket, 1, &mut few),
        Err(SewError::ShortCloth { need: 8, have: 7 })
    );
    assert_eq!(few, 7, "不足不扣料");
    assert_eq!(entry("base:sewing_table")["fields"]["cloth_per_jacket"], 8);
    assert_eq!(
        entry("base:work_jacket_t1")["fields"]["recipes"][0]["inputs"]["cloth"],
        8
    );
}

#[test]
fn small_garments_take_four_cloth_only_at_tier_one() {
    let mut cloth = 9;
    sew(Garment::Gloves, 1, &mut cloth).unwrap();
    sew(Garment::Hood, 1, &mut cloth).unwrap();
    assert_eq!(cloth, 1);
    assert_eq!(sew(Garment::Hood, 2, &mut cloth), Err(SewError::NoRecipe));
    assert_eq!(cloth_needed(Garment::Gloves, 3), None);
    assert_eq!(cloth_needed(Garment::Jacket, 4), None);
    let e = entry("base:work_gloves_t1");
    assert_eq!(e["provisional"], true);
    assert_eq!(e["fields"]["recipes"][0]["inputs"]["cloth"], 4);
    assert!(entry("base:work_hood_t3")["fields"]
        .get("recipes")
        .is_none());
}

#[test]
fn garments_have_two_module_slots() {
    let mut cloth = 8;
    let mut g = sew(Garment::Jacket, 1, &mut cloth).unwrap();
    assert_eq!(g.install("m1"), Ok(()));
    assert_eq!(g.install("m1"), Err(SlotError::Duplicate));
    assert_eq!(g.install("m2"), Ok(()));
    assert_eq!(g.install("m3"), Err(SlotError::Full));
    assert!(g.remove("m1"));
    assert!(!g.remove("m1"));
    assert_eq!(g.install("m3"), Ok(()));
    assert_eq!(g.modules(), ["m2", "m3"]);
    for id in [
        "base:work_jacket_t1",
        "base:work_gloves_t2",
        "base:work_hood_t3",
    ] {
        assert_eq!(entry(id)["fields"]["module_slots"], MODULE_SLOTS);
    }
}

#[test]
fn enrich_table_uses_one_ore_and_four_rigid_and_crush_gives_three() {
    let (mut ore, mut rigid) = (5, 14);
    assert_eq!(enrich(&mut ore, &mut rigid, 3), Ok(3));
    assert_eq!((ore, rigid), (2, 2));
    assert_eq!(
        enrich(&mut ore, &mut rigid, 1),
        Err(EnrichShort { ore: 0, rigid: 2 })
    );
    assert_eq!((ore, rigid), (2, 2), "不够整批不做");
    assert_eq!(crush(3), 9);
    assert_eq!(crush(1), 3);
    let s = shard();
    let clusters: Vec<&Value> = s["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| cluster_ore(e["id"].as_str().unwrap()).is_some())
        .collect();
    assert_eq!(clusters.len(), 8);
    for c in clusters {
        let r = &c["fields"]["recipes"][0];
        assert_eq!(r["inputs"]["base:essence_rigid"], 4);
        assert_eq!(r["inputs"].as_object().unwrap().len(), 2);
        assert_eq!(c["fields"]["crush_powder"], 3);
        assert_eq!(c["tier"], 2);
        assert_eq!(r["machine"], "base:enrich_table");
    }
}

#[test]
fn dye_vat_costs_no_essence() {
    assert_eq!(dye_essence_cost(), 0);
    let e = entry("base:dye_vat");
    assert_eq!(e["provisional"], true);
    assert_eq!(e["fields"]["essence"], 0);
    assert_eq!(entry("base:enrich_table")["tier"], 2);
}
