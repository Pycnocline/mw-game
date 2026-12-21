//! 法阵与仪式组（二）玩法验收：读分片，驱动公开接口。期望值由登记册说明列手工推导。

use mw_rites::magic_ritual_circles_2::*;
use mw_rites::{add_mod, Mod, RiteError};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const GROUP: &str = "magic-ritual-circles-2";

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
    let want: BTreeSet<String> = plan[GROUP]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 17);
    let mut declared: BTreeSet<String> = DECOR.iter().map(|s| s.to_string()).collect();
    declared.extend([FORAGE_BASE, CONCENTRATE_MOD, HERB_BUNDLE].map(String::from));
    declared.extend(POTIONS.iter().map(|(_, p)| p.to_string()));
    assert_eq!(declared, want);
}

#[test]
fn forage_base_takes_two_points_and_cuts_gather_time() {
    let e = entry(FORAGE_BASE);
    assert_eq!(e["fields"]["points"], FORAGE_POINTS);
    assert_eq!(FORAGE_POINTS, 2);
    assert_eq!(e["fields"]["gather_time_pct_delta"], -20);
    // 10 秒采集 → 8 秒；7 毫秒 × 0.8 = 5.6 向上取整 6。
    assert_eq!(forage_gather_ms(10_000), 8_000);
    assert_eq!(forage_gather_ms(7), 6);
    assert_eq!(forage_gather_ms(0), 0);
    assert_eq!(potion_of(FORAGE_BASE), Some("base:potion_forage"));
    assert_eq!(potion_of("base:brew_base_deft"), Some("base:potion_deft"));
    assert_eq!(potion_of("base:brew_base_swift"), None);
}

#[test]
fn concentrate_takes_two_points_and_yields_two_bottles() {
    let e = entry(CONCENTRATE_MOD);
    assert_eq!(e["fields"]["points"], 2);
    assert!(e["provisional"].as_bool().unwrap());
    assert_eq!(e["fields"]["bottles_per_brew"], 2);
    assert_eq!((bottles(0), bottles(1), bottles(3)), (1, 2, 2));
    // 基料 2 点 + 浓缩 2 点 = 4；再加一个 2 点修饰 = 6，满；之后拒绝。
    let used = add_mod(0, Mod::Base).unwrap();
    let used = add_concentrate(used).unwrap();
    assert_eq!(used, 4);
    let used = add_mod(used, Mod::Boost).unwrap();
    assert_eq!(used, 6);
    assert_eq!(add_concentrate(used), Err(RiteError::NoCapacity));
    assert_eq!(add_concentrate(5), Err(RiteError::NoCapacity));
    assert_eq!(add_concentrate(4), Ok(6));
    assert_eq!(CAULDRON_POINTS, 6);
}

#[test]
fn potions_and_herbs_are_registered() {
    for (_, p) in POTIONS {
        assert_eq!(entry(p)["fields"]["family"], "work_efficiency");
    }
    assert_eq!(
        entry(HERB_BUNDLE)["fields"]["used_for"],
        "brew_base_ingredient"
    );
}

#[test]
fn decor_is_inert_and_only_marks_count_for_circles() {
    assert_eq!(DECOR.len(), 12);
    for id in DECOR {
        let e = entry(id);
        assert_eq!(e["tier"], 0, "{id}");
        assert_eq!(e["fields"]["functional"], false, "{id}");
        assert!(is_decor(id));
        assert!(!counts_for_circle(id));
    }
    assert!(counts_for_circle(CIRCLE_MARK));
    assert!(!is_decor(CIRCLE_MARK));
    assert_eq!(
        entry("base:deco_glyph_floor")["fields"]["counts_for_circle"],
        false
    );
    assert_eq!(entry("base:deco_chandelier")["fields"]["glow_only"], true);
    assert_eq!(
        entry("base:deco_crystal_lamp")["fields"]["dyeable_by_material"],
        true
    );
    assert!(entry("base:deco_chandelier")["fields"]
        .get("dyeable_by_material")
        .is_none());
}
