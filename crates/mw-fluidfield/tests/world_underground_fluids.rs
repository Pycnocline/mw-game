//! Group `world-underground-fluids`: shard coverage, pump settle order, stable device
//! numbers and the gauge. Expected numbers are derived by hand from the field formula
//! in the design table (q0 = 100, R0 = 10 000), not read back from the module.
//!
//! The package has no JSON dependency, so shard text is scanned directly: ids by the
//! `"id": "..."` lines the shard writer emits, plan ids by the quoted lines of the group.

use mw_fluidfield::world_underground_fluids::*;
use mw_fluidfield::{Field, FieldId, Ledger, CYCLE_MS};
use std::collections::BTreeSet;

const GROUP: &str = "world-underground-fluids";

fn read(rel: &str) -> String {
    let path = format!("{}/../mw-content/data/{rel}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).unwrap()
}

fn quoted(line: &str) -> Option<&str> {
    let rest = line.split('"').nth(3)?;
    Some(rest)
}

fn shard_ids(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| l.trim_start().starts_with("\"id\": \""))
        .map(|l| quoted(l).unwrap().to_owned())
        .collect()
}

fn plan_ids() -> BTreeSet<String> {
    let text = read("shard-plan.json");
    let head = format!("\"{GROUP}\": [");
    let mut out = BTreeSet::new();
    let mut inside = false;
    for line in text.lines() {
        if line.trim() == head {
            inside = true;
        } else if inside {
            if line.trim_start().starts_with(']') {
                break;
            }
            out.insert(
                line.trim()
                    .trim_end_matches(',')
                    .trim_matches('"')
                    .to_owned(),
            );
        }
    }
    out
}

fn entry(id: &str) -> String {
    let text = read(&format!("shards/{GROUP}/shard.json"));
    let key = format!("\"id\": \"{id}\"");
    let start = text.find(&key).unwrap_or_else(|| panic!("missing {id}"));
    let rest = &text[start + key.len()..];
    rest[..rest.find("\"id\": \"").unwrap_or(rest.len())].to_owned()
}

fn field() -> Field {
    Field {
        id: FieldId { x: 1, z: 2 },
        fluid: "crude_oil".into(),
        reserve: 10_000,
        rate: 100,
    }
}

#[test]
fn shard_ids_equal_plan() {
    let text = read(&format!("shards/{GROUP}/shard.json"));
    assert!(text.contains(&format!("\"group\": \"{GROUP}\"")));
    let list = shard_ids(&text);
    let have: BTreeSet<String> = list.iter().cloned().collect();
    let want = plan_ids();
    assert_eq!(list.len(), have.len());
    assert_eq!(have, want);
    assert_eq!(want.len(), 18);
}

#[test]
fn pump_and_separator_tiers() {
    assert_eq!(pump_block_id(1), None);
    for t in 2u8..=6 {
        let id = pump_block_id(t).unwrap();
        assert_eq!(id, format!("base:pump_t{t}"));
        let e = entry(id);
        assert!(e.contains(&format!("\"tier\": {t}")), "{id}");
        assert!(e.contains("\"cycle_ms\": 10000"), "{id}");
    }
    assert_eq!(pump_block_id(7), None);
    assert_eq!(CYCLE_MS, 10_000);
    assert!(entry("base:pump_manual").contains("\"tier\": 1"));
    for t in 3u8..=5 {
        assert_eq!(
            separator_block_id(t),
            Some(format!("base:hab_gas_separator_t{t}").as_str())
        );
    }
    assert_eq!((separator_block_id(2), separator_block_id(6)), (None, None));
}

#[test]
fn pumps_settle_in_ascending_number_order() {
    // q0=100, R0=10000：第 1 台 ⌊100×10000÷10000⌋=100，余 9900；
    // 第 2 台 ⌊100×9900÷10000⌋=99，余 9801；第 3 台 ⌊100×9801÷10000⌋=98，余 9703。
    let (f, mut l) = (field(), Ledger::new());
    let out = settle_cycle(&mut l, &f, &[3, 1, 2]);
    assert_eq!(out, vec![(1, 100), (2, 99), (3, 98)]);
    assert_eq!(l.reserve(&f), 9_703);
    // 与传入顺序、重复编号无关。
    let (f2, mut l2) = (field(), Ledger::new());
    assert_eq!(settle_cycle(&mut l2, &f2, &[2, 2, 3, 1, 1]), out);
    assert_eq!(l, l2);
    // 没有设备就不抽。
    assert!(settle_cycle(&mut l2, &f2, &[]).is_empty());
    assert_eq!(l2.reserve(&f2), 9_703);
}

#[test]
fn pad_numbers_are_stable_per_field() {
    assert!(entry("base:pump_pad").contains("\"stable_device_number\": true"));
    let (a, b) = (FieldId { x: 0, z: 0 }, FieldId { x: 5, z: 5 });
    let mut pads = Pads::new();
    assert_eq!([pads.place(a), pads.place(a), pads.place(a)], [1, 2, 3]);
    // 另一块田的编号独立。
    assert_eq!(pads.place(b), 1);
    // 拆掉 2 号：1、3 不变，新底座得 4，不回收 2。
    assert!(pads.remove(a, 2));
    assert!(!pads.remove(a, 2));
    assert_eq!(pads.numbers(a), vec![1, 3]);
    assert_eq!(pads.place(a), 4);
    assert_eq!(pads.numbers(a), vec![1, 3, 4]);
    assert_eq!(pads.numbers(b), vec![1]);
    assert!(pads.numbers(FieldId { x: 9, z: 9 }).is_empty());
}

#[test]
fn gauge_reports_rate_reserve_ratio_and_cycles() {
    let (f, mut l) = (field(), Ledger::new());
    // 满田：产率 100，储量 1000‰。降到维持产量要 158 个周期：
    // 逐周期 R ← R − ⌊R÷100⌋，到 R=2081 时 ⌊R÷100⌋=20 不高于 ⌊q0÷5⌋=20。
    let g = gauge(&l, &f);
    assert_eq!(
        (g.rate, g.reserve_permille, g.cycles_to_sustained),
        (100, 1000, 158)
    );
    // 抽 3 个周期后储量 9703：产率 ⌊100×9703÷10000⌋=97，970‰，还差 155 个周期。
    settle_cycle(&mut l, &f, &[1, 2, 3]);
    let g = gauge(&l, &f);
    assert_eq!(
        (g.rate, g.reserve_permille, g.cycles_to_sustained),
        (97, 970, 155)
    );
    // 读数不改动账本。
    assert_eq!(l.reserve(&f), 9_703);
}

#[test]
fn fluids_map_to_field_names() {
    for (id, name) in [
        ("base:fluid_crude", "crude_oil"),
        ("base:fluid_gas", "light_gas"),
        ("base:fluid_brine", "fluid_brine"),
        ("base:fluid_geothermal", "fluid_geothermal"),
        ("base:fluid_noble_near", "fluid_noble_near"),
        ("base:fluid_noble_far", "fluid_noble_far"),
        ("base:fluid_noble_deep", "fluid_noble_deep"),
    ] {
        assert_eq!(field_fluid_name(id), Some(name));
        assert!(
            entry(id).contains(&format!("\"field_fluid\": \"{name}\"")),
            "{id}"
        );
    }
    assert_eq!(field_fluid_name("base:fluid_water"), None);
    assert!(entry("base:fluid_geothermal").contains("\"tier\": 2"));
}
