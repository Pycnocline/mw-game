//! Group `industry-circuits`: shard coverage, filter caps, the door and the
//! locked chip yield. Expected values come from the design table, not the module.

use mw_machine::industry_circuits::*;
use serde_json::Value;
use std::collections::BTreeSet;

const GROUP: &str = "industry-circuits";

fn read(rel: &str) -> Value {
    let path = format!("{}/../mw-content/data/{rel}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    read(&format!("shards/{GROUP}/shard.json"))["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("missing {id}"))
        .clone()
}

fn room(tier: u8, filter: Filter, purity: u8) -> CleanRoom {
    let mut r = CleanRoom::new(tier, filter).unwrap();
    r.raise(purity);
    r
}

#[test]
fn shard_ids_equal_plan() {
    let want: BTreeSet<String> = read("shard-plan.json")[GROUP]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let shard = read(&format!("shards/{GROUP}/shard.json"));
    assert_eq!(shard["group"], GROUP);
    let list: Vec<String> = shard["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = list.iter().cloned().collect();
    assert_eq!(list.len(), have.len());
    assert_eq!(have, want);
    assert_eq!(want.len(), 20);
}

#[test]
fn filters_cap_cleanliness_at_95_99_100() {
    for (tier, cap) in [(1u8, 95u8), (2, 99), (3, 100)] {
        let f = Filter::from_tier(tier).unwrap();
        assert_eq!(f.cap(), cap);
        assert_eq!(entry(&f.id())["fields"]["purity_cap"], cap);
        let mut r = CleanRoom::new(3, f).unwrap();
        r.raise(200);
        assert_eq!(r.purity(), cap);
    }
    assert!(Filter::from_tier(0).is_none() && Filter::from_tier(4).is_none());
}

#[test]
fn door_drops_to_70_only_from_above() {
    let mut r = room(4, Filter::T3, 100);
    r.open_door();
    assert_eq!(r.purity(), 70);
    let mut low = room(4, Filter::T3, 40);
    low.open_door();
    assert_eq!(low.purity(), 40);
    assert_eq!(entry("base:cleanroom_door")["fields"]["open_purity"], 70);
}

#[test]
fn chip_yield_bands() {
    for (purity, chips) in [(100u8, 8u8), (99, 8), (98, 7), (95, 7), (94, 6), (90, 6)] {
        assert_eq!(chips_at(purity), Some(chips), "purity {purity}");
    }
    assert_eq!(chips_at(89), None);
    assert_eq!(chips_at(0), None);
    let bands = &entry("base:chip_g3")["fields"]["yield_by_purity"];
    assert_eq!(bands[0]["min_purity"], 99);
    assert_eq!(bands[2]["chips"], 6);
}

#[test]
fn filter_decides_the_best_yield() {
    // Ceiling 95 reaches only the 7-chip band; 99 and 100 reach 8.
    let best = |f| {
        let mut r = CleanRoom::new(3, f).unwrap();
        r.raise(100);
        r.start_batch().unwrap().chips
    };
    assert_eq!(best(Filter::T1), 7);
    assert_eq!(best(Filter::T2), 8);
    assert_eq!(best(Filter::T3), 8);
}

#[test]
fn yield_is_locked_when_the_batch_starts() {
    let mut r = room(5, Filter::T3, 100);
    let batch = r.start_batch().unwrap();
    r.open_door();
    assert_eq!(r.purity(), 70);
    assert_eq!(batch.chips, 8);
    assert_eq!(r.start_batch(), None);
    r.raise(25);
    assert_eq!(r.start_batch().unwrap().chips, 7);
}

#[test]
fn chips_and_fines_add_up_to_a_batch() {
    for purity in [99u8, 97, 92] {
        let b = room(3, Filter::T3, purity).start_batch().unwrap();
        assert_eq!(b.chips + b.fines(), 8);
    }
    assert_eq!(room(3, Filter::T3, 95).start_batch().unwrap().fines(), 1);
    assert_eq!(room(3, Filter::T3, 90).start_batch().unwrap().fines(), 2);
    assert_eq!(room(3, Filter::T3, 99).start_batch().unwrap().fines(), 0);
}

#[test]
fn swapping_the_filter_lowers_the_room() {
    let mut r = room(6, Filter::T3, 100);
    r.set_filter(Filter::T1);
    assert_eq!(r.purity(), 95);
    r.lower(10);
    assert_eq!(r.purity(), 85);
    r.lower(200);
    assert_eq!(r.purity(), 0);
}

#[test]
fn controller_tiers_and_item_ids() {
    assert!(CleanRoom::new(2, Filter::T1).is_none());
    assert!(CleanRoom::new(7, Filter::T1).is_none());
    for t in 3..=6u8 {
        let r = CleanRoom::new(t, Filter::T1).unwrap();
        assert_eq!(entry(&r.block_id())["tier"], t);
    }
    for g in 2..=5u8 {
        assert_eq!(entry(&wafer_id(g).unwrap())["kind"], "item");
        assert_eq!(entry(&chip_id(g).unwrap())["fields"]["batch_chips"], 8);
    }
    assert_eq!(wafer_id(1), None);
    assert_eq!(chip_id(6), None);
    let si = entry("material:silicon");
    assert_eq!(
        (
            &si["tier"],
            &si["fields"]["hardness"],
            &si["fields"]["conductive"]
        ),
        (&3.into(), &6.into(), &true.into())
    );
}
