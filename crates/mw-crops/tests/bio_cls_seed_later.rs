//! 后期种子袋玩法验收：读分片，驱动 `bio_cls_seed_later` 与既有地块、杂交接口。
//! 期望值取自登记册说明列，手工推导。

use mw_crops::bio_cls_seed_later::*;
use mw_crops::{try_cross, CropTable, Mature, PlotEnv, PlotEvent, PlotState, Soil, Traits};
use mw_genome::{Climate, SeqRoller, SiteView};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn entries() -> Vec<Value> {
    let p = format!("{ROOT}/shards/bio-cls-seed-later/shard.json");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    v["entries"].as_array().unwrap().clone()
}

fn entry(id: &str) -> Value {
    entries().into_iter().find(|e| e["id"] == id).unwrap()
}

fn tr(growth: u8, fruit: u8, resist: u8) -> Traits {
    Traits {
        growth,
        fruit,
        resist,
    }
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["bio-cls-seed-later"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = entries()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 20);
    let keys: BTreeSet<String> = SEED_KEYS.iter().map(|k| format!("base:seed_{k}")).collect();
    assert_eq!(keys, want);
}

#[test]
fn every_seed_points_to_its_crop_with_three_traits_up_to_fifteen() {
    for key in SEED_KEYS {
        let e = entry(&format!("base:seed_{key}"));
        let f = &e["fields"];
        assert_eq!(f["crop"], format!("base:crop_{key}"), "{key}");
        assert_eq!(f["trait_max"], 15, "{key}");
        assert_eq!(
            f["traits"],
            serde_json::json!(["growth", "fruit", "resist"])
        );
        assert_eq!(e["provisional"], false, "{key}");
        let bag = seed_bag(key, tr(0, 0, 0)).unwrap();
        assert_eq!(bag.item(), format!("base:seed_{key}"));
        assert_eq!(bag.crop(), f["crop"].as_str().unwrap());
    }
}

#[test]
fn sources_split_thirteen_and_seven_and_match_data() {
    let tags = |key: &str| -> Vec<String> {
        entry(&format!("base:seed_{key}"))["fields"]["source"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect()
    };
    for key in &SEED_KEYS[..13] {
        let s = seed_sources(key).unwrap();
        assert_eq!(
            s,
            [SeedSource::WildGarden, SeedSource::SeedExtractor],
            "{key}"
        );
        assert!(!s.contains(&SeedSource::GrassCut));
        let want: Vec<String> = s.iter().map(|x| x.tag().to_owned()).collect();
        assert_eq!(tags(key), want, "{key}");
    }
    for key in &SEED_KEYS[13..] {
        let s = seed_sources(key).unwrap();
        assert_eq!(s, [SeedSource::GrassCut, SeedSource::WildGarden], "{key}");
        let want: Vec<String> = s.iter().map(|x| x.tag().to_owned()).collect();
        assert_eq!(tags(key), want, "{key}");
    }
    assert_eq!(&SEED_KEYS[12], &"garlic");
    assert_eq!(&SEED_KEYS[13], &"leek");
    assert!(seed_sources("wheat").is_none());
}

#[test]
fn traits_above_fifteen_and_foreign_seeds_are_rejected() {
    assert!(seed_bag("coffee", tr(15, 15, 15)).is_ok());
    assert!(seed_bag("coffee", tr(16, 0, 0)).is_err());
    assert!(seed_bag("coffee", tr(0, 16, 0)).is_err());
    assert!(seed_bag("coffee", tr(0, 0, 16)).is_err());
    assert!(seed_bag("wheat", tr(0, 0, 0)).is_err());
    assert!(seed_bag_from_item("base:crop_coffee", tr(0, 0, 0)).is_err());
    let bag = seed_bag_from_item("base:seed_tea", tr(3, 4, 5)).unwrap();
    assert_eq!((bag.key, bag.traits), ("tea", tr(3, 4, 5)));
}

const TABLE: &str = r#"{"crops":[
 {"id":"base:crop_coffee","temp":3,"temp_tol":1,"humid":1,"humid_tol":1,
  "stages":4,"stage_ms":60000,"rate_milli":1000,"produce":"base:produce_coffee"}]}"#;

#[test]
fn planted_bag_keeps_traits_and_growth_trait_shortens_stages() {
    let t = CropTable::from_json(TABLE).unwrap();
    let env = PlotEnv {
        climate: Climate { temp: 3, humid: 1 },
        watered: true,
        below2: None,
    };
    let plant = |tr: Traits| {
        let bag = seed_bag("coffee", tr).unwrap();
        plant_bag(&t, &bag, 0).unwrap()
    };
    let mut slow = plant(tr(0, 0, 0));
    let mut fast = plant(tr(8, 0, 0));
    assert_eq!(fast.traits(), tr(8, 0, 0));
    let mut soil = Soil { nutrient: 50 };
    assert!(slow
        .advance_to(1, &t, &mut soil, &env, 100, true)
        .is_empty());
    assert!(fast
        .advance_to(1, &t, &mut soil, &env, 100, true)
        .is_empty());
    // 长势 8：⌈6,000,000 ÷ 140⌉ = 42,858 毫秒每阶段；长势 0 为 60,000。
    assert_eq!(
        slow.state(),
        PlotState::Growing {
            stage: 1,
            due_ms: 60_000
        }
    );
    assert_eq!(
        fast.state(),
        PlotState::Growing {
            stage: 1,
            due_ms: 42_858
        }
    );
    // 四阶段合计 171,432 毫秒收获 1 件（基础 1,000 千分件，结实 0）。
    let ev = fast.advance_to(171_432, &t, &mut soil, &env, 100, true);
    assert!(matches!(
        &ev[..],
        [PlotEvent::Harvest {
            at_ms: 171_432,
            items: 1,
            ..
        }]
    ));
}

#[test]
fn bag_of_unknown_crop_does_not_plant() {
    let t = CropTable::from_json(TABLE).unwrap();
    let tea = seed_bag("tea", tr(1, 1, 1)).unwrap();
    assert!(plant_bag(&t, &tea, 0).is_none());
}

struct Open;
impl SiteView for Open {
    fn climate(&self) -> Climate {
        Climate { temp: 3, humid: 1 }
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
fn bag_traits_feed_cross_inheritance() {
    let t = CropTable::from_json(TABLE).unwrap();
    let m = |pos_id, traits| Mature {
        pos_id,
        crop: 0,
        traits,
    };
    let a = seed_bag("coffee", tr(6, 10, 14)).unwrap().traits;
    let b = seed_bag("coffee", tr(10, 4, 14)).unwrap().traits;
    // 两株成熟：概率 1000，掷 500 通过；取亲本；作物选择；三项性状取平均 8、7、14，
    // 漂移掷 7000 为 +1：9、8、15（抗性不超过 15）。
    let mut r = SeqRoller::new(&[500, 0, 0, 0, 7000, 7000, 7000]);
    let kid = try_cross(&t, &[m(1, a), m(2, b)], &Open, &mut r).unwrap();
    assert_eq!(kid.traits, tr(9, 8, 15));
}
