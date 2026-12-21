//! Group `world-mobile-stations-later`: shard coverage and the station tools.
//! Expected numbers are derived by hand from the catalog description column.

use mw_oredist::world_mobile_stations::Station;
use mw_oredist::world_mobile_stations_later::*;
use serde_json::Value;
use std::collections::BTreeSet;

const GROUP: &str = "world-mobile-stations-later";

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
    assert_eq!(want.len(), 6);
    assert_eq!(entry("base:trophy_world_first_station")["kind"], "trigger");
}

#[test]
fn window_counts_one_mass_and_scale_estimates() {
    assert_eq!(entry("base:station_window")["fields"]["mass"], 1);
    // 100 块站体 + 20 扇窗 = 120 点质量。
    assert_eq!(station_mass(100, 20), 120);
    assert_eq!(scale_reading(37), 37);
    // 质量 120：起航推力 ⌈120/50⌉ = 3，一个推进单元推力 10 已够；燃料 ⌈120/20⌉ = 6。
    let e = estimate(120, 1);
    assert_eq!((e.thrust, e.thrust_gap, e.fuel_per_leg), (10, 0, 6));
    assert!(e.can_depart);
    // 质量 600 需要推力 12，一个单元差 2，两个单元够。
    assert_eq!(estimate(600, 1).thrust_gap, 2);
    assert!(!estimate(600, 1).can_depart && estimate(600, 2).can_depart);
}

#[test]
fn nav_console_reads_mass_thrust_and_affordable_legs() {
    // 质量 101：燃料 ⌈101/20⌉ = 6；持有 20 燃料可走 3 段。
    let n = nav_readout(101, 1, 20);
    assert_eq!(n.estimate.fuel_per_leg, 6);
    assert_eq!(n.legs_affordable, 3);
    assert_eq!(nav_readout(0, 0, 5).legs_affordable, 0);
}

#[test]
fn permission_panel_modes_and_shared_list() {
    let mut c = StationConfig::new(1);
    // 默认仅所有者。
    assert!(c.permits(1) && !c.permits(2));
    c.access = Access::Everyone;
    assert!(c.permits(2));
    c.access = Access::Listed;
    assert!(!c.permits(2));
    assert!(c.allow(2) && !c.allow(2));
    assert!(c.permits(2) && !c.permits(3));
    assert!(c.revoke(2) && !c.revoke(2) && !c.permits(2));
    // 所有者在任何档位都可以。
    c.access = Access::OwnerOnly;
    assert!(c.permits(1));
}

#[test]
fn config_terminal_names_station() {
    let mut c = StationConfig::new(1);
    assert!(c.set_name("北极星"));
    c.icon = 3;
    c.color = 0x33AAFF;
    assert_eq!((c.name(), c.icon, c.color), ("北极星", 3, 0x33AAFF));
    assert!(!c.set_name(&"长".repeat(NAME_MAX_CHARS + 1)));
    assert_eq!(c.name(), "北极星");
    assert_eq!(entry("base:station_config_terminal")["provisional"], true);
}

#[test]
fn trophy_fires_once_on_first_completed_leg() {
    let mut s = Station::new(100, 1, 50);
    let mut t = FirstStationTrophy::default();
    s.depart().unwrap();
    assert!(!t.awarded());
    s.arrive();
    assert!(t.on_leg_completed() && t.awarded());
    s.depart().unwrap();
    s.arrive();
    assert!(!t.on_leg_completed());
}
