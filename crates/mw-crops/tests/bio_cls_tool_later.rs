//! 后期手持工具玩法验收：读分片，驱动 `bio_cls_tool_later` 公开接口。
//! 期望值取自登记册说明列，手工推导。

use mw_coord::Coord;
use mw_crops::bio_cls_tool_later::*;
use mw_crops::bio_crop_crossing::is_moist;
use mw_crops::Block;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/bio-cls-tool-later/shard.json");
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

fn hive(pos: [Coord; 3], breed: &str) -> WildHive<'_> {
    WildHive { pos, breed }
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["bio-cls-tool-later"]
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
    assert_eq!(want.len(), 6);
}

#[test]
fn locator_points_to_nearest_within_128() {
    assert_eq!(entry("base:tool_hive_locator")["fields"]["range"], 128);
    assert_eq!(entry("base:tool_hive_locator")["provisional"], true);
    let hives = [
        hive([100, 64, 0], "base:wild_hive"),
        hive([30, 64, 40], "base:wild_hive_frost"),
        hive([-60, 64, 0], "base:wild_hive"),
    ];
    let here = [0, 64, 0];
    assert_eq!(
        locate_hive(here, &hives, None, &[]),
        Locate::Found {
            index: 1,
            dist_sq: 2500
        }
    );
    // 过滤已鉴定的普通蜂种：跳过霜蜂巢，取 60 格外的那处。
    let known = ["base:wild_hive"];
    assert_eq!(
        locate_hive(here, &hives, Some("base:wild_hive"), &known),
        Locate::Found {
            index: 2,
            dist_sq: 3600
        }
    );
}

#[test]
fn locator_reports_none_in_range_and_unidentified_filter() {
    let far = [hive([129, 64, 0], "base:wild_hive")];
    assert_eq!(
        locate_hive([0, 64, 0], &far, None, &[]),
        Locate::NoneInRange
    );
    assert_eq!(LOCATOR_NONE_MSG, "范围内没有");
    // 恰在 128 格上算在范围内。
    let edge = [hive([128, 64, 0], "base:wild_hive")];
    assert_eq!(
        locate_hive([0, 64, 0], &edge, None, &[]),
        Locate::Found {
            index: 0,
            dist_sq: 16_384
        }
    );
    // 过滤的蜂种未鉴定，不能指向。
    assert_eq!(
        locate_hive([0, 64, 0], &edge, Some("base:wild_hive"), &["base:other"]),
        Locate::NotIdentified
    );
    assert_eq!(
        locate_hive([0, 64, 0], &edge, Some("base:other"), &["base:other"]),
        Locate::NoneInRange
    );
    assert_eq!(locate_hive([0, 64, 0], &[], None, &[]), Locate::NoneInRange);
}

#[test]
fn grafter_always_drops_mixed_on_pollinated_and_five_percent_native_otherwise() {
    let e = entry("base:tool_grafter");
    assert_eq!(e["fields"]["unpollinated"]["chance_bp"], 500);
    for roll in [0, 499, 500, 9999] {
        let g = graft(true, roll);
        assert_eq!((g.drop, g.leaves_kept), (GraftDrop::Mixed, Some(true)));
    }
    assert_eq!(graft(false, 0).drop, GraftDrop::Native);
    assert_eq!(graft(false, 499).drop, GraftDrop::Native);
    assert_eq!(graft(false, 500).drop, GraftDrop::Nothing);
    assert_eq!(graft(false, 9999).drop, GraftDrop::Nothing);
    // 判定值 0 至 9,999 均匀时恰有 500 个落入 5%。
    assert_eq!(
        (0..10_000u16)
            .filter(|r| graft(false, *r).drop == GraftDrop::Native)
            .count(),
        500
    );
}

#[test]
fn watering_can_moistens_3x3_for_ten_minutes() {
    assert_eq!(
        entry("base:tool_watering_can")["fields"]["moist_ms"],
        600_000
    );
    let land = [
        [5, 64, 5],
        [6, 64, 6],
        [4, 64, 4],
        [7, 64, 5],
        [5, 65, 5],
        [5, 64, 3],
    ];
    let got = water_area([5, 64, 5], &land, 1_000);
    assert_eq!(got, vec![(0, 601_000), (1, 601_000), (2, 601_000)]);
    // 10 分钟内按湿润计，到期即止；没有水源也成立。
    assert!(!is_moist(false, 0));
    assert!(moist_with_can(false, Some(601_000), 600_999));
    assert!(!moist_with_can(false, Some(601_000), 601_000));
    assert!(moist_with_can(true, None, 0));
    assert!(!moist_with_can(false, None, 0));
}

#[test]
fn scoop_gives_queen_and_drones_and_hive_recovers_after_fifteen_minutes() {
    let mut spot = ScoopSpot::default();
    assert_eq!(spot.scoop(1_000, 3), Ok((1, 3)));
    assert_eq!(spot.scoop(1_000 + 899_999, 3), Err(1));
    assert_eq!(spot.remaining_ms(1_000 + 450_000), 450_000);
    assert_eq!(spot.scoop(1_000 + 900_000, 2), Ok((1, 2)));
    assert_eq!(
        SCOOP_REGEN_MS,
        entry("base:tool_hive_scoop")["fields"]["regen_ms"]
    );
}

#[test]
fn probe_reports_readings_and_stall_cause() {
    let ok = probe(60, true, Some("base:substrate"), 12, None);
    assert_eq!(
        (ok.nutrient, ok.moist, ok.light, ok.stalled),
        (60, true, 12, None)
    );
    assert_eq!(ok.substrate.as_deref(), Some("base:substrate"));
    let dry = probe(10, false, None, 7, Some(&Block::Dry));
    assert_eq!(dry.stalled, Some(StallCause::Dry));
    let low = probe(
        10,
        true,
        None,
        7,
        Some(&Block::Nutrient { need: 30, have: 10 }),
    );
    assert_eq!(
        low.stalled,
        Some(StallCause::Nutrient { need: 30, have: 10 })
    );
}

#[test]
fn basket_has_twelve_slots_and_only_seeds_ingredients_feed() {
    assert_eq!(entry("base:tool_basket")["fields"]["slots"], BASKET_SLOTS);
    let mut b = Basket::new();
    assert_eq!(
        b.insert("base:sword", ItemClass::Other, 1, 64),
        1,
        "其他物品退回"
    );
    assert_eq!(b.insert("base:seed_x", ItemClass::Seed, 70, 64), 0);
    assert_eq!((b.used_slots(), b.count("base:seed_x")), (2, 70));
    assert_eq!(
        b.insert("base:seed_x", ItemClass::Seed, 58, 64),
        0,
        "补满同种未满格"
    );
    assert_eq!(b.used_slots(), 2);
    // 再放 10 种各 1 个占满 12 格，之后放不下。
    for i in 0..10 {
        assert_eq!(
            b.insert(&format!("base:food_{i}"), ItemClass::Ingredient, 1, 64),
            0
        );
    }
    assert_eq!(b.used_slots(), 12);
    assert_eq!(b.insert("base:feed", ItemClass::Feed, 5, 64), 5);
}
