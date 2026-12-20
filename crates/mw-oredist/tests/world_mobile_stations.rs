//! Group `world-mobile-stations`: shard coverage, mass and thrust rules, fuel per leg,
//! shuttle fuel and cargo ownership. Expected numbers come from the catalog description.

use mw_oredist::world_mobile_stations::*;
use serde_json::Value;
use std::collections::BTreeSet;

const GROUP: &str = "world-mobile-stations";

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
    assert_eq!(want.len(), 16);
}

#[test]
fn hull_mass_and_thruster_thrust() {
    assert_eq!(entry("base:station_hull")["fields"]["mass"], 1);
    assert_eq!((mass(0), mass(500)), (0, 500));
    for t in [5u8, 6, 7] {
        let e = entry(thruster_block_id(t).unwrap());
        assert_eq!(e["tier"], t);
        assert_eq!(e["fields"]["thrust"], 10);
    }
    assert_eq!(thruster_block_id(4), None);
    assert_eq!((thrust(0), thrust(3)), (0, 30));
}

#[test]
fn departure_needs_thrust_at_least_one_fiftieth_of_mass() {
    // 质量 500 需要推力 ≥ 10：1 个推进单元刚好。
    assert_eq!(thrust_needed(500), 10);
    assert!(can_depart(1, 500));
    assert!(!can_depart(0, 500));
    // 质量 501 需要推力 ≥ 10.02，向上取整为 11：1 个单元（10）不够，还差 1。
    assert_eq!(thrust_needed(501), 11);
    assert!(!can_depart(1, 501));
    assert_eq!(thrust_gap(1, 501), 1);
    assert!(can_depart(2, 501));
    // 质量 1000 需要 20：差 20（无单元）、10（1 个）、0（2 个）。
    assert_eq!(
        (
            thrust_gap(0, 1000),
            thrust_gap(1, 1000),
            thrust_gap(2, 1000)
        ),
        (20, 10, 0)
    );
    // 空站没有起航门槛。
    assert!(can_depart(0, 0));
}

#[test]
fn fuel_per_leg_is_ceiling_of_mass_over_20() {
    for (m, f) in [
        (0, 0),
        (1, 1),
        (20, 1),
        (21, 2),
        (40, 2),
        (41, 3),
        (500, 25),
        (501, 26),
    ] {
        assert_eq!(fuel_per_leg(m), f, "mass {m}");
    }
    assert_eq!(
        entry("base:station_fuel_tank")["fields"]["fuel_per_leg"],
        "ceil(mass/20)"
    );
    // 往返梭单程 20，来回 40。
    assert_eq!(entry("base:station_shuttle")["fields"]["one_way_fuel"], 20);
    assert_eq!(
        (shuttle_fuel(0), shuttle_fuel(1), shuttle_fuel(2)),
        (0, 20, 40)
    );
}

#[test]
fn departure_checks_thrust_then_fuel_and_spends_fuel() {
    // 质量 501：单元不够时先报推力。
    let mut weak = Station::new(501, 1, 1000);
    assert_eq!(weak.depart(), Err(DepartError::Thrust { gap: 1 }));
    assert_eq!(weak.fuel(), 1000);
    // 质量 500，2 个单元，燃料只有 24（需要 25）：报燃料不足且不扣。
    let mut s = Station::new(500, 2, 24);
    assert_eq!(s.depart(), Err(DepartError::Fuel { need: 25, have: 24 }));
    assert!(!s.sailing());
    // 补到 60：起航扣 25，余 35；航行中不能再起航。
    let mut s = Station::new(500, 2, 60);
    assert_eq!(s.depart(), Ok(()));
    assert_eq!((s.fuel(), s.sailing()), (35, true));
    assert_eq!(s.depart(), Err(DepartError::Sailing));
    s.arrive();
    assert_eq!(s.depart(), Ok(()));
    assert_eq!(s.fuel(), 10);
}

#[test]
fn cargo_is_in_transit_while_sailing_then_delivered_once() {
    let mut s = Station::new(100, 1, 100);
    s.receive(4);
    assert_eq!((s.delivered(), s.in_transit()), (4, 0));
    s.depart().unwrap();
    s.receive(3);
    s.receive(2);
    assert_eq!((s.delivered(), s.in_transit()), (4, 5));
    s.arrive();
    assert_eq!((s.delivered(), s.in_transit()), (9, 0));
    // 重复到达不会重复交付。
    s.arrive();
    assert_eq!((s.delivered(), s.in_transit()), (9, 0));
}
