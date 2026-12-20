//! 野生植物玩法验收：读分片，驱动 `bio_wild_flora` 公开接口。
//! 期望值取自登记册说明列与设计文档验收样例，手工推导。

use mw_crops::bio_wild_flora::*;
use mw_crops::{CropTable, Mature, RegenSpot, Traits};
use mw_genome::{Climate, SeqRoller, SiteView};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/bio-wild-flora/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(s: &Value, id: &str) -> Value {
    s["entries"]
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
    let want: BTreeSet<String> = plan["bio-wild-flora"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let s = shard();
    let have: BTreeSet<String> = s["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 10);
}

#[test]
fn berry_bush_regrows_after_ten_minutes() {
    let s = shard();
    let e = entry(&s, "base:wild_berry_bush");
    assert_eq!(e["fields"]["yield"][1], 3);
    assert_eq!(e["fields"]["regen_ms"], 600_000);
    let w = Climate { temp: 2, humid: 1 };
    let def = wild_def(
        WildKind::BerryBush,
        mw_genome::Window {
            temp: 2,
            temp_tol: 1,
            humid: 2,
            humid_tol: 1,
        },
    );
    let mut spot = RegenSpot::default();
    assert_eq!(spot.harvest(&def, 0), Ok(3));
    // 采摘后 599 秒仍需 1 秒；第 600 秒再得 3 个，不会积累成 6 个。
    assert_eq!(spot.harvest(&def, 599_000), Err(1_000));
    assert_eq!(spot.harvest(&def, 700_000), Ok(3));
    assert_eq!(spot.remaining_ms(700_000), 600_000);
    assert!(mw_crops::region_plants(&[def], w).len() == 1);
}

#[test]
fn fiber_grass_cuts_two_and_regrows_after_fifteen_minutes() {
    let s = shard();
    let e = entry(&s, "base:wild_fiber_grass");
    assert_eq!(e["fields"]["yield"][1], 2);
    assert_eq!(e["fields"]["regen_ms"], 900_000);
    let def = wild_def(WildKind::FiberGrass, FIBER_CROP_WINDOW);
    let mut spot = RegenSpot::default();
    assert_eq!(spot.harvest(&def, 10_000), Ok(2));
    assert_eq!(spot.harvest(&def, 909_999), Err(1));
    assert_eq!(spot.harvest(&def, 910_000), Ok(2));
}

#[test]
fn fiber_crop_window_is_temperate_plus_minus_two() {
    let e = entry(&shard(), "base:crop_fiber");
    let w = &e["fields"]["window"];
    assert_eq!(
        (
            w["temp"].as_u64(),
            w["temp_tol"].as_u64(),
            w["humid"].as_u64(),
            w["humid_tol"].as_u64()
        ),
        (Some(2), Some(2), Some(1), Some(1))
    );
    // 温±2 覆盖寒（0）至炽（4）；常±1 覆盖干（0）至湿（2）。
    for temp in 0..=4 {
        for humid in 0..=2 {
            assert!(FIBER_CROP_WINDOW.check(Climate { temp, humid }).is_ok());
        }
    }
}

#[test]
fn transplant_gives_wild_strain_seed_bags() {
    for (kind, item, crop) in [
        (WildKind::BerryBush, "base:seed_berry", "base:crop_berry"),
        (WildKind::FiberGrass, "base:seed_fiber", "base:crop_fiber"),
    ] {
        let bag = transplant(kind);
        assert_eq!((bag.item, bag.crop), (item, crop));
        assert_eq!(
            bag.traits,
            Traits {
                growth: 2,
                fruit: 2,
                resist: 2
            }
        );
        let e = entry(&shard(), kind.block_id());
        assert_eq!(e["fields"]["dig_result"], item);
        assert_eq!(e["fields"]["dig_tool"], "base:tool_transplant_spade");
    }
}

struct Open;
impl SiteView for Open {
    fn climate(&self) -> Climate {
        Climate { temp: 2, humid: 1 }
    }
    fn block_within(&self, _: &str, _: u8) -> bool {
        false
    }
    fn fluid_micro(&self, _: &str) -> u32 {
        0
    }
    fn region(&self) -> &str {
        "test"
    }
}

#[test]
fn transplanted_wild_strain_crosses_with_drift() {
    let json = r#"{"crops":[{"id":"base:crop_fiber","temp":2,"temp_tol":2,"humid":1,"humid_tol":1,
        "stages":3,"stage_ms":60000,"rate_milli":1000,"produce":"base:fiber"}]}"#;
    let t = CropTable::from_json(json).unwrap();
    let wild = transplant(WildKind::FiberGrass).traits;
    let p = |pos_id| Mature {
        pos_id,
        crop: 0,
        traits: wild,
    };
    // 两株成熟：杂交概率 1000；掷 500 通过；取亲本；作物选择；三项性状漂移掷 7000 即 +1。
    let mut r = SeqRoller::new(&[500, 0, 0, 0, 7000, 7000, 7000]);
    let kid = mw_crops::try_cross(&t, &[p(1), p(2)], &Open, &mut r).unwrap();
    assert_eq!(
        kid.traits,
        Traits {
            growth: 3,
            fruit: 3,
            resist: 3
        }
    );
    // 单株不杂交。
    assert!(mw_crops::try_cross(&t, &[p(1)], &Open, &mut SeqRoller::new(&[])).is_none());
}

#[test]
fn rope_and_glue_recipes_match_data_and_rules() {
    let s = shard();
    let r = &entry(&s, "base:rope")["fields"]["recipes"][0];
    assert_eq!(r["inputs"][0][1], 3);
    assert_eq!(r["outputs"][0][1], 1);
    assert_eq!(braid_rope(7), (2, 1));
    assert_eq!(braid_rope(2), (0, 2));
    let g = &entry(&s, "base:glue")["fields"]["recipes"][0];
    assert_eq!(g["machine"], "base:furnace");
    assert_eq!(boil_glue(4), 4);
}
