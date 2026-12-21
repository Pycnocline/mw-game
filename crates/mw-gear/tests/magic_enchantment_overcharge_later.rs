//! 工具与护甲模块（后续批）玩法验收：读分片，驱动公开接口。期望值由登记册说明列手工推导。

use mw_gear::magic_enchantment_overcharge_later::*;
use mw_gear::Shape;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const GROUP: &str = "magic-enchantment-overcharge-later";

fn shard() -> Value {
    let p = format!("{ROOT}/shards/{GROUP}/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap()
        .clone()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let ids = |v: &Value| -> BTreeSet<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_str().unwrap().to_owned())
            .collect()
    };
    let have: BTreeSet<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, ids(&plan[GROUP]));
    assert_eq!(have.len(), 6);
}

#[test]
fn fell_takes_at_most_32_logs_one_extra_wear_each() {
    // 说明列：相连原木最多 32 块，每块多耗 1 点耐久。
    assert_eq!(
        fell_plan(5),
        FellPlan {
            felled: 5,
            extra_wear: 5
        }
    );
    assert_eq!(
        fell_plan(32),
        FellPlan {
            felled: 32,
            extra_wear: 32
        }
    );
    assert_eq!(
        fell_plan(100),
        FellPlan {
            felled: 32,
            extra_wear: 32
        }
    );
    assert_eq!(
        fell_plan(0),
        FellPlan {
            felled: 0,
            extra_wear: 0
        }
    );
    assert!(fell_fits(Shape::Axe));
    assert!(!fell_fits(Shape::Pickaxe));
    let e = entry("base:module_fell");
    assert_eq!(e["fields"]["max_logs"], 32);
    assert_eq!(e["fields"]["extra_wear_per_block"], 1);
    assert_eq!(e["provisional"], true);
}

#[test]
fn survey_shows_spectrum_and_zone_without_energy() {
    let r = survey_reading(&[("tough", 3), ("flow", 0), ("cast", 2)], 400, 1_000);
    assert_eq!(
        r.spectrum,
        vec![("cast".to_owned(), 2), ("tough".to_owned(), 3)]
    );
    assert_eq!((r.zone_cur, r.zone_cap), (400, 1_000));
    assert_eq!(SURVEY_ENERGY, 0);
    assert_eq!(entry("base:module_survey")["fields"]["energy"], 0);
}

#[test]
fn step_climbs_one_block_only() {
    assert!(step_up(0));
    assert!(step_up(1));
    assert!(!step_up(2));
    assert_eq!(entry("base:module_step")["fields"]["max_rise"], 1);
}

#[test]
fn spring_adds_half_and_pairs_with_cushion() {
    // 1,000 毫格 +50% = 1,500；1,001 向下取整 1,501。
    assert_eq!(spring_jump_mm(1_000), 1_500);
    assert_eq!(spring_jump_mm(1_001), 1_501);
    assert!(boots_compatible(
        "base:module_spring",
        "base:module_cushion"
    ));
    assert!(!boots_compatible(
        "base:module_spring",
        "base:module_spring"
    ));
    let e = entry("base:module_spring");
    assert_eq!(e["fields"]["jump_bonus_pct"], 50);
    assert_eq!(e["fields"]["compatible_with"][0], "base:module_cushion");
}

#[test]
fn tread_ignores_ice_and_mire() {
    assert_eq!(tread_effect(Terrain::Ice, false, 600), (1_000, true));
    assert_eq!(tread_effect(Terrain::Ice, true, 600), (1_000, false));
    assert_eq!(tread_effect(Terrain::Mire, false, 600), (600, false));
    assert_eq!(tread_effect(Terrain::Mire, true, 600), (1_000, false));
    assert_eq!(tread_effect(Terrain::Normal, false, 600), (1_000, false));
}

#[test]
fn multi_tool_switches_forms_and_shares_durability() {
    let mut t = MultiTool::new();
    assert_eq!(t.form(), "pickaxe");
    assert_eq!(t.fell(3), None, "镐形态不能伐木");
    assert!(t.switch("axe"));
    assert!(!t.switch("sword"));
    assert_eq!(t.form(), "axe");
    assert_eq!(t.fell(10).unwrap().extra_wear, 10);
    assert_eq!(t.remaining(), 1_490);
    assert!(t.switch("hoe"));
    assert_eq!(t.remaining(), 1_490, "切换不耗耐久，形态共用");
    assert!(t.use_once(1_490));
    assert!(!t.use_once(1));
    assert_eq!(t.remaining(), 0);
    assert!(t.install("base:module_fell").is_ok());
    assert!(t.install("base:module_step").is_ok());
    assert_eq!(MULTI_MODULE_SLOTS, 2);
    assert!(t.install("base:module_survey").is_err());
    assert_eq!(t.modules().len(), 2);
    let e = entry("base:multi_tool_t3");
    assert_eq!(e["fields"]["durability"], 1_500);
    assert_eq!(e["fields"]["module_slots"], 2);
}
