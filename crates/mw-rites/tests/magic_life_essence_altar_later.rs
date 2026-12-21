//! 生质祭坛（后续批）玩法验收：读分片，驱动公开接口。期望值由登记册说明列手工推导。

use mw_rites::magic_life_essence_altar_later::*;
use mw_rites::RiteError;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");
const GROUP: &str = "magic-life-essence-altar-later";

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

fn map(pairs: &[(&str, u32)]) -> BTreeMap<String, u32> {
    pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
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
    assert_eq!(have.len(), 12);
}

#[test]
fn stasis_crate_stops_spoilage_and_blocks_auto_take() {
    assert_eq!(STASIS_SLOTS, 27);
    assert_eq!(entry("base:stasis_crate")["fields"]["slots"], 27);
    assert_eq!(spoil_advance(5_000, true), 0);
    assert_eq!(spoil_advance(5_000, false), 5_000);
    assert!(!reactor_may_take(true));
    assert!(reactor_may_take(false));
}

#[test]
fn portable_altar_uses_stock_then_inflow_at_10_per_second() {
    let f = &entry("base:life_altar_portable")["fields"];
    assert_eq!(
        (f["cap_ml"].as_u64(), f["speed_ml_per_s"].as_u64()),
        (Some(2_000), Some(10))
    );
    // 成本 1,000，储量满：1,000 ÷ 10 每秒 = 100 秒。
    assert_eq!(portable_run_ms(1_000, 2_000, 0), 100_000);
    // 储量 400、外部供给每秒 5：前 400 用 40 秒，后 600 用 120 秒。
    assert_eq!(portable_run_ms(1_000, 400, 5), 160_000);
    // 外部供给不低于 10：按 10 每秒，不更快。
    assert_eq!(portable_run_ms(1_000, 0, 50), 100_000);
}

#[test]
fn clay_jar_holds_one_liquid_up_to_1000_ml() {
    let mut j = Jar::default();
    assert_eq!(j.fill(Liquid::Water, 700), Ok(700));
    assert_eq!(j.fill(Liquid::Water, 500), Ok(300), "只装得下 300");
    assert!(j.fill(Liquid::Biomass, 10).is_err(), "不能混装");
    assert_eq!(j.pour(1_500), 1_000);
    assert_eq!(j.contents(), None);
    assert_eq!(j.fill(Liquid::Biomass, 5), Ok(5));
    assert_eq!(entry("base:clay_jar")["fields"]["cap_ml"], JAR_ML);
}

#[test]
fn grower_advances_one_crop_per_ten_seconds_for_three_ml() {
    let mut g = Grower::new(7);
    let mut bal = 10;
    // 25 秒内到点 2 次，扣 6，余 4。
    let picks = g.step(25_000, &mut bal, 5);
    assert_eq!((picks.len(), bal), (2, 4));
    assert!(picks.iter().all(|&i| i < 5));
    // 再 5 秒到第 3 次，余 1；之后不够 3 毫升就停，周期停在到点。
    assert_eq!(g.step(5_000, &mut bal, 5).len(), 1);
    assert_eq!(bal, 1);
    assert!(g.step(30_000, &mut bal, 5).is_empty());
    assert_eq!(bal, 1, "不足不扣费");
    bal += 2;
    assert_eq!(
        g.step(1, &mut bal, 5).len(),
        1,
        "补足后立即补一次，不补算积压"
    );
    assert_eq!(bal, 0);
    // 100 毫秒一步与一次 25 秒挑选结果相同。
    let mut a = Grower::new(7);
    let mut b = Grower::new(7);
    let (mut ba, mut bb) = (10, 10);
    let whole = a.step(25_000, &mut ba, 5);
    let parts: Vec<usize> = (0..250).flat_map(|_| b.step(100, &mut bb, 5)).collect();
    assert_eq!((whole, ba), (parts, bb));
    assert_eq!(entry("base:area_grower")["fields"]["cost_ml"], 3);
}

#[test]
fn placer_fills_gaps_and_pauses_with_report() {
    assert!(in_area(4, -4, 0));
    assert!(!in_area(5, 0, 0));
    assert!(!in_area(0, 0, -5));
    let mut chest = map(&[("stone", 2), ("dirt", 10)]);
    let run = place_missing(&map(&[("stone", 5), ("dirt", 3)]), &mut chest);
    assert_eq!(run.placed, 5);
    assert_eq!(run.missing, map(&[("stone", 3)]));
    assert_eq!(chest, map(&[("stone", 0), ("dirt", 7)]));
}

#[test]
fn leveler_counts_surplus_and_fill_with_pause() {
    assert_eq!(level_column(10, 7), (3, 0));
    assert_eq!(level_column(7, 10), (0, 3));
    assert_eq!(level_column(7, 7), (0, 0));
    let mut chest = map(&[("dirt", 2)]);
    let run = level_fill("dirt", 3, &mut chest);
    assert_eq!((run.placed, run.missing), (2, map(&[("dirt", 1)])));
}

#[test]
fn orb_rune_adds_ten_percent_up_to_four() {
    assert_eq!(orb_rune_cap(5_000, 0), 5_000);
    assert_eq!(orb_rune_cap(5_000, 2), 6_000);
    assert_eq!(orb_rune_cap(5_000, 9), 7_000, "只有 4 枚生效");
    assert_eq!(
        entry("base:life_altar_rune_orb")["fields"]["max_effective"],
        4
    );
}

#[test]
fn haste_costs_two_ml_per_second_and_switches_off_when_short() {
    let mut h = Haste::default();
    assert_eq!(h.enable(1), Err(RiteError::Insufficient(1)));
    assert_eq!(h.speed_permille(), 1_000);
    h.enable(5).unwrap();
    assert_eq!(h.speed_permille(), 1_200);
    let mut bal = 5;
    assert!(h.step(500, &mut bal));
    assert_eq!(bal, 4, "半秒 1 毫升");
    assert!(h.step(1_000, &mut bal));
    assert_eq!(bal, 2);
    assert!(h.step(1_000, &mut bal));
    assert_eq!(bal, 0);
    assert!(!h.step(1_000, &mut bal), "不够 2 毫升自动关闭");
    assert_eq!(h.speed_permille(), 1_000);
}

#[test]
fn click_sigils_charge_listed_costs() {
    assert_eq!(click_cost_ml("base:sigil_compress"), Some(1));
    assert_eq!(click_cost_ml("base:sigil_light"), Some(1));
    assert_eq!(click_cost_ml("base:sigil_grow"), Some(5));
    assert_eq!(click_cost_ml("base:sigil_water"), Some(2));
    assert_eq!(click_cost_ml("base:sigil_haste"), None);
    for (id, cost) in [
        ("base:sigil_compress", 1),
        ("base:sigil_light", 1),
        ("base:sigil_grow", 5),
        ("base:sigil_water", 2),
    ] {
        assert_eq!(entry(id)["fields"]["cost_ml"], cost, "{id}");
    }
    let mut bal = 1;
    assert_eq!(
        compress(8, &mut bal),
        Err(RiteError::Refused("不足 9 个".into()))
    );
    assert_eq!(compress(20, &mut bal), Ok((1, 11)));
    assert_eq!(bal, 0);
    assert_eq!(compress(20, &mut bal), Err(RiteError::Insufficient(1)));
    let mut bal = 5;
    assert!(water_click(&mut bal, true).is_err());
    assert_eq!(bal, 5, "高温区不扣费");
    assert!(water_click(&mut bal, false).is_ok());
    assert_eq!(bal, 3);
    let mut low = 4;
    assert_eq!(spend(&mut low, 5), Err(RiteError::Insufficient(1)));
    assert_eq!(low, 4);
}
