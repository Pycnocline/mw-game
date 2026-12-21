//! 法阵与仪式（后续批）玩法验收：读分片，驱动公开接口。期望值由登记册说明列手工推导。

use mw_rites::magic_ritual_circles_2::counts_for_circle;
use mw_rites::magic_ritual_circles_later::*;
use mw_rites::RiteError;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const GROUP: &str = "magic-ritual-circles-later";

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
    assert_eq!(have.len(), 24);
}

fn dirt_ring() -> [String; TRANSMUTE_NEIGHBOURS] {
    std::array::from_fn(|_| "dirt".to_owned())
}

#[test]
fn slow_transmuter_converts_one_neighbour_every_ten_seconds() {
    let recipes = [("dirt", "grass")];
    let mut t = Transmuter::default();
    let mut ring = dirt_ring();
    assert!(t.step(9_999, &mut ring, &recipes).is_empty());
    assert_eq!(
        t.step(1, &mut ring, &recipes),
        vec![(0, "grass".to_owned())]
    );
    // 一次走 20 秒：再转两个，下标 1、2。
    let done = t.step(20_000, &mut ring, &recipes);
    assert_eq!(done, vec![(1, "grass".to_owned()), (2, "grass".to_owned())]);
    assert_eq!(ring.iter().filter(|b| *b == "grass").count(), 3);
    // 没有可转的方块：什么都不变。
    let mut other: [String; TRANSMUTE_NEIGHBOURS] = std::array::from_fn(|_| "stone".to_owned());
    assert!(t.step(30_000, &mut other, &recipes).is_empty());
    assert_eq!(entry("base:slow_transmuter")["fields"]["period_ms"], 10_000);
    assert_eq!(entry("base:slow_transmuter")["fields"]["power"], false);
}

#[test]
fn distillery_turns_two_herbs_and_100_ml_into_one_extract_in_8_seconds() {
    let r = &entry("base:herb_distillery")["fields"]["recipes"][0];
    assert_eq!(r["inputs"]["herb_bundle"], 2);
    assert_eq!(r["inputs"]["water_ml"], 100);
    assert_eq!(r["time_ms"], 8_000);
    let mut d = Distillery::default();
    let (mut herbs, mut water) = (1, 250);
    assert_eq!(
        d.start(&mut herbs, &mut water),
        Err(RiteError::Insufficient(1))
    );
    assert_eq!((herbs, water), (1, 250), "缺料不扣");
    let (mut herbs, mut water) = (5, 250);
    d.start(&mut herbs, &mut water).unwrap();
    assert_eq!((herbs, water), (3, 150));
    assert!(d.start(&mut herbs, &mut water).is_err(), "蒸馏中不能再开");
    // 7,999 毫秒不出；断电不前进；再 1 毫秒出 1 份。耗能 8 秒 × 8 = 64 能 = 64,000 毫能。
    let (n1, e1) = d.step(7_999, true);
    assert_eq!((n1, e1), (0, 63_992));
    assert_eq!(d.step(5_000, false), (0, 0));
    let (n2, e2) = d.step(1, true);
    assert_eq!((n2, e1 + e2), (1, 64_000));
    assert_eq!(d.step(1_000, true), (0, 0), "空闲不耗能");
}

#[test]
fn planner_lists_missing_marks_without_placing() {
    let required = [(0, 1), (0, -1), (1, 0), (-1, 0), (0, 1)];
    let placed = BTreeSet::from([(1, 0), (0, 1)]);
    assert_eq!(missing_marks(&required, &placed), vec![(-1, 0), (0, -1)]);
    assert!(missing_marks(&required, &BTreeSet::from(required)).is_empty());
    assert_eq!(
        entry("base:ritual_planner")["fields"]["places_blocks"],
        false
    );
}

#[test]
fn clear_sky_blocks_rain_for_ten_minutes_inside_range_only() {
    assert!(rain_blocked(1_000, 1_000, true));
    assert!(rain_blocked(1_000, 1_000 + 599_999, true));
    assert!(!rain_blocked(1_000, 1_000 + 600_000, true));
    assert!(!rain_blocked(1_000, 5_000, false), "范围外不受影响");
    assert!(!rain_blocked(1_000, 500, true), "还没开始");
    let c = entry("base:ritual_clear");
    assert_eq!(c["fields"]["duration_ms"], 600_000);
    assert_eq!(c["fields"]["ritual_tier"], 1);
}

#[test]
fn timber_ritual_fells_mature_trees_and_replants_each() {
    let trees = [
        Tree {
            mature: true,
            logs: 5,
        },
        Tree {
            mature: false,
            logs: 4,
        },
        Tree {
            mature: true,
            logs: 3,
        },
    ];
    assert_eq!(timber_ritual(&trees), (8, 2));
    assert_eq!(timber_ritual(&[]), (0, 0));
    assert_eq!(entry("base:ritual_timber")["fields"]["ritual_tier"], 2);
}

#[test]
fn new_bases_take_two_points_and_potions_scale_as_listed() {
    // 熬釜共 6 点：已有 4 点再加基料刚好 6，已有 5 点不行。
    assert_eq!(add_base(0), Ok(2));
    assert_eq!(add_base(4), Ok(6));
    assert_eq!(add_base(5), Err(RiteError::NoCapacity));
    assert_eq!(add_extract(5), Ok(6));
    assert_eq!(add_extract(6), Err(RiteError::NoCapacity));
    assert_eq!(breath_ms(30_000), 60_000);
    assert_eq!(heat_stay_ms(45_000), 90_000);
    assert_eq!(carry_limit(100), 125);
    assert_eq!(carry_limit(101), 126);
    for (base, potion) in BASES {
        assert_eq!(entry(base)["fields"]["potion"], potion);
        assert_eq!(entry(base)["fields"]["cauldron_points"], 2);
        assert_eq!(entry(potion)["fields"]["brewed_from"], base);
    }
    assert_eq!(entry("base:herb_extract")["fields"]["cauldron_points"], 1);
    assert_eq!(
        entry("base:herb_extract")["fields"]["replaces_herb_bundles"],
        2
    );
}

#[test]
fn fertilizer_advances_one_stage_and_stops_at_last() {
    assert_eq!(fertilize(2, 5), 3);
    assert_eq!(fertilize(5, 5), 5);
    assert_eq!(
        entry("base:harmony_fertilizer")["fields"]["stages_per_use"],
        1
    );
}

#[test]
fn decor_matches_register_and_never_counts_for_circles() {
    assert_eq!(DECOR_LATER.len(), 11);
    for dec in DECOR_LATER {
        let e = entry(dec.id);
        let f = &e["fields"];
        assert_eq!(f["function"], "none", "{}", dec.id);
        assert!(!counts_for_circle(dec.id), "{}", dec.id);
        assert_eq!(
            f.get("dyeable").and_then(Value::as_bool).unwrap_or(false),
            dec.dyeable,
            "{}",
            dec.id
        );
        assert_eq!(
            f.get("glows").and_then(Value::as_bool).unwrap_or(false),
            dec.glows,
            "{}",
            dec.id
        );
    }
    let crystal = entry("base:deco_crystal_block");
    assert_eq!(crystal["fields"]["colors"].as_array().unwrap().len(), 4);
    assert_eq!(crystal["fields"]["adds_stability"], 0);
    assert_eq!(entry("base:deco_statue")["fields"]["poses"], 3);
}
