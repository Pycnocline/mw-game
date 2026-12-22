//! 作物杂交与农田玩法验收：读分片，驱动 `bio_crop_crossing` 与既有地块、杂交接口。
//! 期望值取自登记册说明列与设计文档验收样例，手工推导。

use mw_crops::bio_crop_crossing::*;
use mw_crops::{try_cross, Block, CropTable, Mature, Plot, PlotEnv, PlotEvent, Soil, Traits};
use mw_genome::{Climate, SeqRoller, SiteView};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn entries() -> Vec<Value> {
    let p = format!("{ROOT}/shards/bio-crop-crossing/shard.json");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    v["entries"].as_array().unwrap().clone()
}

fn entry(id: &str) -> Value {
    entries().into_iter().find(|e| e["id"] == id).unwrap()
}

fn table() -> CropTable {
    crop_table_from_entries(&entries()).unwrap()
}

// 名称、温度带（寒凉温暖炽）与容差、湿度带（干常湿）与容差、阶段数、阶段毫秒、千分件。
type Row = (
    &'static str,
    &'static str,
    u8,
    &'static str,
    u8,
    u8,
    u32,
    u32,
);
const CROPS: [Row; 13] = [
    ("wheat", "温", 1, "常", 1, 4, 60_000, 1500),
    ("rye", "凉", 1, "干", 1, 4, 60_000, 1300),
    ("rice", "暖", 1, "湿", 0, 4, 66_000, 1800),
    ("maize", "暖", 1, "常", 1, 4, 60_000, 1600),
    ("carrot", "凉", 1, "常", 1, 3, 60_000, 1400),
    ("cabbage", "寒", 1, "常", 1, 4, 54_000, 1500),
    ("potato", "凉", 1, "常", 1, 4, 60_000, 1700),
    ("bean", "温", 1, "常", 0, 3, 60_000, 1200),
    ("pumpkin", "温", 1, "常", 1, 5, 60_000, 1000),
    ("tomato", "暖", 1, "常", 1, 4, 60_000, 1500),
    ("chili", "炽", 1, "干", 1, 4, 60_000, 1100),
    ("melon", "炽", 1, "常", 1, 5, 60_000, 1000),
    ("berry", "温", 1, "湿", 1, 3, 50_000, 1500),
];

fn temp(w: &str) -> u64 {
    ["寒", "凉", "温", "暖", "炽"]
        .iter()
        .position(|x| *x == w)
        .unwrap() as u64
}
fn humid(w: &str) -> u64 {
    ["干", "常", "湿"].iter().position(|x| *x == w).unwrap() as u64
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["bio-crop-crossing"]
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
    assert_eq!(want.len(), 33);
}

#[test]
fn crop_rows_match_register_and_seeds_point_back() {
    let t = table();
    assert_eq!(t.defs.len(), 13);
    for (name, tw, tt, hw, ht, stages, ms, milli) in CROPS {
        let id = format!("base:crop_{name}");
        let d = &t.defs[usize::from(t.index(&id).unwrap())];
        assert_eq!(u64::from(d.window.temp), temp(tw), "{name}");
        assert_eq!(d.window.temp_tol, tt, "{name}");
        assert_eq!(u64::from(d.window.humid), humid(hw), "{name}");
        assert_eq!(d.window.humid_tol, ht, "{name}");
        assert_eq!(
            (d.stages, d.stage_ms, d.rate_milli),
            (stages, ms, milli),
            "{name}"
        );
        assert_eq!(d.produce, mw_crops::bio_cls_crop_later::produce_id(name));
        assert_eq!(entry(&id)["provisional"], true);
        let seed = format!("base:seed_{name}");
        assert_eq!(seed_crop(&seed).as_deref(), Some(id.as_str()));
        assert_eq!(entry(&seed)["fields"]["crop"], id);
        assert_eq!(entry(&seed)["fields"]["trait_max"], 15);
    }
}

#[test]
fn maturity_time_follows_growth_trait() {
    let t = table();
    let w = &t.defs[usize::from(t.index("base:crop_wheat").unwrap())];
    let tr = |growth| Traits {
        growth,
        fruit: 0,
        resist: 0,
    };
    // 长势 8：⌈6,000,000 ÷ 140⌉ = 42,858，四阶段 171,432；长势 0 为 240,000。
    assert_eq!(maturity_ms(w.stages, w.stage_ms, tr(8)), 171_432);
    assert_eq!(maturity_ms(w.stages, w.stage_ms, tr(0)), 240_000);
}

fn env(c: Climate) -> PlotEnv<'static> {
    PlotEnv {
        climate: c,
        watered: true,
        below2: None,
    }
}
const TEMPERATE: Climate = Climate { temp: 2, humid: 1 };

#[test]
fn nutrient_runs_out_after_three_growths_and_partitions_agree() {
    let t = table();
    let tr = Traits {
        growth: 8,
        fruit: 10,
        resist: 4,
    };
    for parts in [1u64, 9] {
        let mut plot = Plot::plant(0, tr, 0);
        let mut soil = Soil { nutrient: 25 };
        let mut ev = Vec::new();
        for i in 1..=parts {
            ev.extend(plot.advance_to(
                514_296 * i / parts,
                &t,
                &mut soil,
                &env(TEMPERATE),
                100,
                true,
            ));
        }
        // 每次完整生长 171,432 毫秒、耗 8 点养分：25 点只够 3 次，余 1 点，第 4 次缺 1 点。
        let harvests = ev
            .iter()
            .filter(|e| matches!(e, PlotEvent::Harvest { .. }))
            .count();
        assert_eq!(harvests, 3);
        assert!(matches!(
            ev.last(),
            Some(PlotEvent::Blocked {
                why: Block::Nutrient { need: 2, have: 1 },
                ..
            })
        ));
        assert_eq!(soil.nutrient, 1);
    }
}

#[test]
fn climate_band_and_resist_widening() {
    let t = table();
    // 麦：温±1，覆盖凉至暖；炽（4）超出。
    let hot = Climate { temp: 4, humid: 1 };
    let mut plot = Plot::plant(
        0,
        Traits {
            growth: 0,
            fruit: 0,
            resist: 0,
        },
        0,
    );
    let mut soil = Soil { nutrient: 50 };
    let ev = plot.advance_to(1_000, &t, &mut soil, &env(hot), 100, true);
    assert!(matches!(
        &ev[..],
        [PlotEvent::Blocked {
            why: Block::Climate(_),
            ..
        }]
    ));
    let mut plot = Plot::plant(
        0,
        Traits {
            growth: 0,
            fruit: 0,
            resist: 5,
        },
        0,
    );
    assert!(plot
        .advance_to(1_000, &t, &mut soil, &env(hot), 100, true)
        .is_empty());
}

struct Open;
impl SiteView for Open {
    fn climate(&self) -> Climate {
        TEMPERATE
    }
    fn block_within(&self, _: &str, _: u8) -> bool {
        false
    }
    fn fluid_micro(&self, _: &str) -> u32 {
        0
    }
    fn region(&self) -> &str {
        ""
    }
}

fn mature(pos_id: u32) -> Mature {
    Mature {
        pos_id,
        crop: 0,
        traits: Traits {
            growth: 6,
            fruit: 15,
            resist: 0,
        },
    }
}

#[test]
fn cross_probability_by_mature_neighbors() {
    let t = table();
    let go = |n: u32, first_roll: u16| {
        let nb: Vec<_> = (1..=n).map(mature).collect();
        let mut r = SeqRoller::new(&[first_roll, 0, 0, 0, 5000, 5000, 5000]);
        try_cross(&t, &nb, &Open, &mut r).is_some()
    };
    // 3 株概率 1,500；2 株 1,000。
    assert!(go(3, 1499) && !go(3, 1500));
    assert!(go(2, 999) && !go(2, 1000));
    let mut none = SeqRoller::new(&[]);
    assert!(try_cross(&t, &[mature(1)], &Open, &mut none).is_none());
}

#[test]
fn cross_check_ticks_ignore_update_cadence() {
    assert_eq!(cross_checks_between(1_000, 1_000, 30_999), 0);
    assert_eq!(cross_checks_between(1_000, 1_000, 31_000), 1);
    assert_eq!(cross_checks_between(0, 0, 300_000), 10);
    let whole = cross_checks_between(7_000, 0, 200_000);
    let split: u64 = [(0, 5_000), (5_000, 77_777), (77_777, 200_000)]
        .iter()
        .map(|&(a, b)| cross_checks_between(7_000, a, b))
        .sum();
    assert_eq!((whole, split), (6, 6));
    assert_eq!(
        entry("base:crop_stick_double")["fields"]["cross_check_ms"],
        CROSS_CHECK_MS
    );
}

#[test]
fn sticks_and_planter_box_roles() {
    assert!(StickKind::Single.holds_crop() && !StickKind::Single.crosses());
    assert!(StickKind::Double.crosses() && !StickKind::Double.holds_crop());
    assert!(!StickKind::PlanterBox.crosses() && !StickKind::PlanterBox.automated());
    assert_eq!(
        entry("base:crop_stick_double")["fields"]["min_mature_neighbors"],
        2
    );
}

#[test]
fn farmland_water_tender_and_fertilizer() {
    assert_eq!(entry("base:farmland")["fields"]["nutrient_cap"], 100);
    assert!(water_in_range(4, 1, -4) && !water_in_range(5, 0, 0) && !water_in_range(0, 2, 0));
    assert!(is_moist(true, 0) && is_moist(false, 50) && !is_moist(false, 49));
    assert_eq!(fertilize(0, 1), 25);
    assert_eq!(fertilize(80, 1), 100);
    assert_eq!(entry("base:fertilizer")["fields"]["quarter_nutrient"], 25);
    // 照料器：半径 4，每秒耗电 2，养分低于 25 才补 1/4 份。
    let tf = &entry("base:tender_t1")["fields"];
    assert_eq!(
        (tf["radius"].as_i64(), tf["power_per_s"].as_u64()),
        (Some(4), Some(2))
    );
    assert!(tender_covers(4, -4, 4) && !tender_covers(5, 0, 0));
    assert_eq!(tender_energy_milli(5_000), 10_000);
    let mut soil = Soil { nutrient: 25 };
    let mut fert = 120;
    assert!(!soil.tend(&mut fert));
    soil.nutrient = 24;
    assert!(soil.tend(&mut fert));
    assert_eq!(soil.nutrient, 49);
}
