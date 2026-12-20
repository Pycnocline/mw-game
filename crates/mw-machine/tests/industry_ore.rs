//! Group `industry-ore`: shard coverage, machine tiers, by-products and the
//! prospector. Expected values come from the design table, not the module.

use mw_machine::industry_ore::*;
use serde_json::Value;
use std::collections::BTreeSet;

const GROUP: &str = "industry-ore";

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

fn dep(id: u32, pos: [i64; 3]) -> Deposit {
    Deposit {
        id,
        pos,
        main_ore: "iron".into(),
        composition: vec![("iron".into(), 80), ("nickel".into(), 20)],
        remaining: 900,
        root: [pos[0], pos[1] - 30, pos[2]],
    }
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
fn machine_tier_ranges_and_ids() {
    assert_eq!(OreMachine::Furnace.tiers(), (1, 3));
    assert_eq!(OreMachine::Washer.tiers(), (1, 4));
    assert_eq!(OreMachine::Separator.tiers(), (3, 6));
    assert!(!OreMachine::Furnace.has_tier(4));
    assert!(!OreMachine::Separator.has_tier(2));
    assert_eq!(OreMachine::Furnace.block_id(1).unwrap(), "base:furnace");
    assert_eq!(OreMachine::Furnace.block_id(3).unwrap(), "base:furnace_t3");
    assert_eq!(OreMachine::Washer.block_id(4).unwrap(), "base:washer_t4");
    assert_eq!(
        OreMachine::Separator.block_id(6).unwrap(),
        "base:separator_t6"
    );
    assert_eq!(OreMachine::Separator.block_id(7), None);
    for (m, id) in [
        (OreMachine::Furnace, "base:furnace_t2"),
        (OreMachine::Washer, "base:washer_t3"),
        (OreMachine::Separator, "base:separator_t5"),
    ] {
        let tier = entry(id)["tier"].as_u64().unwrap() as u8;
        assert_eq!(m.block_id(tier).as_deref(), Some(id));
    }
}

#[test]
fn slag_is_lost_and_tailings_are_kept() {
    assert!(!Byproduct::Slag.recoverable());
    assert!(Byproduct::Slag.own_order_line());
    assert!(Byproduct::Tailings.recoverable());
    assert!(!Byproduct::Tailings.own_order_line());
    assert_eq!(entry("base:slag")["fields"]["recoverable"], false);
    assert_eq!(entry("base:tailings")["fields"]["recoverable"], true);

    let mut s = TailingsStore::default();
    s.store(30);
    s.store(12);
    assert_eq!(
        s.take(50),
        Err(NotEnough {
            held: 42,
            wanted: 50
        })
    );
    assert_eq!(s.held(), 42);
    s.take(40).unwrap();
    assert_eq!(s.held(), 2);
}

#[test]
fn quartz_and_outcrops() {
    let q = entry("material:quartz");
    assert_eq!(
        (&q["tier"], &q["fields"]["hardness"]),
        (&1.into(), &7.into())
    );
    assert_eq!(q["fields"]["conductive"], false);
    assert_eq!(outcrop_id("bauxite"), "base:outcrop_bauxite");
    assert_eq!(entry(&outcrop_id("uranium"))["fields"]["ore"], "uranium");
}

#[test]
fn prospector_radii_are_48_96_160() {
    assert_eq!(Prospector::T1.radius(), 48);
    assert_eq!(Prospector::T2.radius(), 96);
    assert_eq!(Prospector::T3.radius(), 160);
    for (n, r) in [(1, 48), (2, 96), (3, 160)] {
        assert_eq!(
            entry(&format!("base:prospector_t{n}"))["fields"]["radius"],
            r
        );
    }
    let o = [0, 64, 0];
    let ds = [
        dep(1, [48, 64, 0]),
        dep(2, [49, 64, 0]),
        dep(3, [0, 64, -96]),
        dep(4, [0, 64, 160]),
    ];
    let ids = |t| scan(t, o, &ds).iter().map(|m| m.id).collect::<Vec<_>>();
    assert_eq!(ids(Prospector::T1), [1]);
    assert_eq!(ids(Prospector::T2), [1, 2, 3]);
    assert_eq!(ids(Prospector::T3), [1, 2, 3, 4]);
    // 35 and 35 apart: straight distance over 48 though each axis is under it.
    assert!(scan(Prospector::T1, o, &[dep(5, [35, 64, 35])]).is_empty());
    assert_eq!(scan(Prospector::T2, o, &[dep(5, [35, 64, 35])]).len(), 1);
}

#[test]
fn prospector_detail_grows_with_tier() {
    let d = [dep(1, [10, 64, 0])];
    let m1 = &scan(Prospector::T1, [0, 64, 0], &d)[0];
    assert_eq!((m1.pos, m1.main_ore.as_str()), ([10, 64, 0], "iron"));
    assert_eq!(
        (&m1.composition, m1.remaining, m1.root),
        (&None, None, None)
    );
    let m2 = &scan(Prospector::T2, [0, 64, 0], &d)[0];
    assert_eq!(m2.composition.as_ref().unwrap().len(), 2);
    assert_eq!((m2.remaining, m2.root), (None, None));
    let m3 = &scan(Prospector::T3, [0, 64, 0], &d)[0];
    assert_eq!((m3.remaining, m3.root), (Some(900), Some([10, 34, 0])));
}

#[test]
fn scan_order_is_nearest_then_id_and_repeatable() {
    let ds = [dep(9, [20, 0, 0]), dep(3, [0, 0, 20]), dep(5, [5, 0, 0])];
    let a = scan(Prospector::T1, [0, 0, 0], &ds);
    assert_eq!(a.iter().map(|m| m.id).collect::<Vec<_>>(), [5, 3, 9]);
    assert_eq!(a, scan(Prospector::T1, [0, 0, 0], &ds));
}

#[test]
fn map_keeps_the_finest_detail() {
    let ds = [dep(1, [10, 64, 0])];
    let mut map = ProspectMap::default();
    assert!(map.is_empty());
    map.record(scan(Prospector::T3, [0, 64, 0], &ds));
    map.record(scan(Prospector::T1, [0, 64, 0], &ds));
    assert_eq!(map.len(), 1);
    let m = map.get(1).unwrap();
    assert_eq!((m.remaining, m.composition.is_some()), (Some(900), true));
    let mut map = ProspectMap::default();
    map.record(scan(Prospector::T1, [0, 64, 0], &ds));
    map.record(scan(Prospector::T2, [0, 64, 0], &ds));
    assert!(map.get(1).unwrap().composition.is_some());
    assert_eq!(map.get(1).unwrap().remaining, None);
}
