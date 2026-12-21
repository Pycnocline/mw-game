//! 后期作物玩法验收：读分片，驱动 `bio_cls_crop_later` 与既有地块接口。
//! 期望值取自登记册说明列，手工推导。

use mw_crops::bio_cls_crop_later::*;
use mw_crops::bio_crop_crossing::maturity_ms;
use mw_crops::{Block, Plot, PlotEnv, PlotEvent, Soil, Traits};
use mw_genome::Climate;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn entries() -> Vec<Value> {
    let p = format!("{ROOT}/shards/bio-cls-crop-later/shard.json");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    v["entries"].as_array().unwrap().clone()
}

// 键、温度带与容差（寒0 凉1 温2 暖3 炽4）、湿度带与容差（干0 常1 湿2）、阶段数、阶段毫秒、千分件。
type Row = (&'static str, u8, u8, u8, u8, u8, u32, u32);
const ROWS: [Row; 20] = [
    ("coffee", 3, 1, 1, 1, 4, 60_000, 1000),
    ("tea", 1, 1, 2, 1, 3, 54_000, 1200),
    ("hops", 1, 1, 1, 1, 3, 54_000, 1000),
    ("grape", 2, 1, 1, 1, 4, 60_000, 1200),
    ("cane", 3, 1, 2, 1, 3, 50_000, 1500),
    ("flax", 1, 1, 1, 1, 4, 60_000, 1100),
    ("bamboo", 3, 1, 2, 1, 3, 40_000, 1800),
    ("cactus", 4, 1, 0, 1, 4, 60_000, 1000),
    ("glowcap", 1, 1, 2, 1, 3, 50_000, 800),
    ("cocoa", 4, 1, 2, 1, 4, 60_000, 1000),
    ("peanut", 2, 1, 1, 1, 4, 60_000, 1100),
    ("cucumber", 2, 1, 1, 1, 3, 50_000, 1500),
    ("garlic", 1, 1, 0, 1, 3, 54_000, 1200),
    ("leek", 1, 1, 1, 1, 3, 54_000, 1400),
    ("beet", 1, 1, 1, 1, 4, 60_000, 1300),
    ("barley", 1, 1, 0, 1, 4, 60_000, 1400),
    ("cotton", 3, 1, 1, 1, 4, 60_000, 1000),
    ("sunseed", 2, 1, 1, 1, 4, 60_000, 1100),
    ("herb", 2, 2, 1, 1, 3, 50_000, 1200),
    ("shroom", 1, 1, 2, 1, 3, 50_000, 1500),
];

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["bio-cls-crop-later"]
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
    let keys: BTreeSet<String> = CROP_KEYS.iter().map(|k| crop_id(k)).collect();
    assert_eq!(keys, want);
}

#[test]
fn every_row_matches_register_and_is_provisional() {
    let es = entries();
    let t = late_crop_table(&es).unwrap();
    assert_eq!(t.defs.len(), 20);
    for (key, tp, tt, hm, ht, stages, ms, milli) in ROWS {
        let d = &t.defs[usize::from(t.index(&crop_id(key)).unwrap())];
        assert_eq!((d.window.temp, d.window.temp_tol), (tp, tt), "{key}");
        assert_eq!((d.window.humid, d.window.humid_tol), (hm, ht), "{key}");
        assert_eq!(
            (d.stages, d.stage_ms, d.rate_milli),
            (stages, ms, milli),
            "{key}"
        );
        assert_eq!(d.produce, produce_id(key), "{key}");
        let e = es
            .iter()
            .find(|e| e["id"] == crop_id(key).as_str())
            .unwrap();
        assert_eq!(e["provisional"], true, "{key}");
    }
}

fn env(c: Climate) -> PlotEnv<'static> {
    PlotEnv {
        climate: c,
        watered: true,
        below2: None,
    }
}
const T0: Traits = Traits {
    growth: 0,
    fruit: 0,
    resist: 0,
};

fn run(key: &str, c: Climate, until: u64, nutrient: u32) -> (Vec<PlotEvent>, Soil) {
    let t = late_crop_table(&entries()).unwrap();
    let mut plot = Plot::plant(t.index(&crop_id(key)).unwrap(), T0, 0);
    let mut soil = Soil { nutrient };
    let ev = plot.advance_to(until, &t, &mut soil, &env(c), 100, true);
    (ev, soil)
}

#[test]
fn coffee_matures_in_four_stages_and_yields_one_item() {
    let t = late_crop_table(&entries()).unwrap();
    let d = &t.defs[usize::from(t.index("base:crop_coffee").unwrap())];
    // 4 阶段 × 60,000 毫秒，长势 0：240,000 毫秒。
    assert_eq!(maturity_ms(d.stages, d.stage_ms, T0), 240_000);
    let warm = Climate { temp: 3, humid: 1 };
    let (ev, soil) = run("coffee", warm, 239_999, 10);
    assert!(ev.is_empty());
    assert_eq!(soil.nutrient, 6, "每阶段耗 1 点，四阶段已全部开始");
    let (ev, _) = run("coffee", warm, 240_000, 10);
    // 基础 1,000 千分件、结实 0（100%）：一次收获 1 件。
    assert!(matches!(
        &ev[..],
        [PlotEvent::Harvest {
            at_ms: 240_000,
            items: 1,
            discarded: 0
        }]
    ));
}

#[test]
fn tea_and_hops_have_three_stages_and_cool_windows() {
    // 茶：凉±1（寒至温）、湿±1（常至湿）；3×54,000 = 162,000 毫秒，1,200 千分件。
    let ok = Climate { temp: 2, humid: 2 };
    let (ev, _) = run("tea", ok, 162_000, 10);
    assert!(matches!(
        &ev[..],
        [PlotEvent::Harvest {
            at_ms: 162_000,
            items: 1,
            ..
        }]
    ));
    // 湿度“干”在茶的窗口之外。
    let (ev, _) = run("tea", Climate { temp: 1, humid: 0 }, 1_000, 10);
    assert!(matches!(
        &ev[..],
        [PlotEvent::Blocked {
            why: Block::Climate(_),
            ..
        }]
    ));
    // 啤酒花：凉±1，常±1；暖（3）超出，寒（0）在内。
    let (ev, _) = run("hops", Climate { temp: 3, humid: 1 }, 1_000, 10);
    assert!(matches!(
        &ev[..],
        [PlotEvent::Blocked {
            why: Block::Climate(_),
            ..
        }]
    ));
    let (ev, _) = run("hops", Climate { temp: 0, humid: 1 }, 162_000, 10);
    assert!(matches!(&ev[..], [PlotEvent::Harvest { items: 1, .. }]));
}

#[test]
fn climate_edges_follow_register_bands() {
    let blocked = |k: &str, temp, humid| {
        let (ev, _) = run(k, Climate { temp, humid }, 1, 10);
        matches!(&ev[..], [PlotEvent::Blocked { .. }])
    };
    // 咖啡 暖±1：温至炽可种，凉不可。
    assert!(!blocked("coffee", 2, 1) && !blocked("coffee", 4, 1) && blocked("coffee", 1, 1));
    // 仙人掌 炽±1、干±1：暖至炽，干至常；湿不可。
    assert!(!blocked("cactus", 3, 0) && !blocked("cactus", 4, 1) && blocked("cactus", 4, 2));
    assert!(blocked("cactus", 2, 0));
    // 香草 温±2：寒至炽全可，常±1：干至湿全可。
    for temp in 0..=4 {
        assert!(!blocked("herb", temp, 1));
    }
    assert!(!blocked("herb", 2, 0) && !blocked("herb", 2, 2));
    // 甘蔗 暖±1、湿±1：温至炽、常至湿。
    assert!(!blocked("cane", 2, 1) && blocked("cane", 2, 0) && blocked("cane", 1, 2));
}

#[test]
fn bamboo_is_fastest_and_yields_most() {
    // 竹：3×40,000 = 120,000 毫秒，基础 1,800 千分件：首次收获 1 件，余 800 千分件留存。
    let warm_wet = Climate { temp: 3, humid: 2 };
    let (ev, _) = run("bamboo", warm_wet, 120_000, 10);
    assert!(matches!(
        &ev[..],
        [PlotEvent::Harvest {
            at_ms: 120_000,
            items: 1,
            ..
        }]
    ));
    // 第二次收获累计 3,600 千分件，共 3 件。
    let (ev, _) = run("bamboo", warm_wet, 240_000, 10);
    let total: u32 = ev
        .iter()
        .map(|e| match e {
            PlotEvent::Harvest { items, .. } => *items,
            _ => 0,
        })
        .sum();
    assert_eq!(total, 3);
}

#[test]
fn night_crops_need_night_unless_in_greenhouse_slot() {
    let es = entries();
    for key in ["glowcap", "shroom"] {
        assert_eq!(light_of(&es, key), Light::Night, "{key}");
    }
    assert_eq!(light_of(&es, "coffee"), Light::Any);
    let day_open = LightSite {
        sky_open: true,
        night: false,
        greenhouse_slot: false,
    };
    assert!(!light_met(Light::Night, day_open));
    assert!(light_met(
        Light::Night,
        LightSite {
            night: true,
            ..day_open
        }
    ));
    assert!(light_met(
        Light::Night,
        LightSite {
            sky_open: false,
            ..day_open
        }
    ));
    assert!(light_met(
        Light::Night,
        LightSite {
            greenhouse_slot: true,
            ..day_open
        }
    ));
    assert!(light_met(Light::Any, day_open));
    let g = es.iter().find(|e| e["id"] == "base:crop_glowcap").unwrap();
    assert_eq!(g["fields"]["greenhouse_slot_light_met"], true);
}

#[test]
fn seed_keys_map_back_only_for_group_crops() {
    assert_eq!(crop_key_of_seed("base:seed_coffee"), Some("coffee"));
    assert_eq!(crop_key_of_seed("base:seed_shroom"), Some("shroom"));
    assert_eq!(crop_key_of_seed("base:seed_wheat"), None);
    assert_eq!(crop_key_of_seed("base:crop_coffee"), None);
    assert!(late_crop_table(&entries()[..19]).is_err());
}
