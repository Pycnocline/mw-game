//! Group `world-orbital-mining-later`: shard coverage, siphon depth rules, motor slots,
//! tower formation, filter panel, booster and drone dock. Numbers come from the catalog text.

use mw_oredist::orbit::{OrbitKind, OrbitSlot};
use mw_oredist::orbital::{schedule, ClumpType};
use mw_oredist::world_orbital_mining_later::*;
use serde_json::Value;
use std::collections::BTreeSet;

const GROUP: &str = "world-orbital-mining-later";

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

fn ty(name: &str, weight: u32) -> ClumpType {
    ClumpType {
        name: name.into(),
        range: (1, 100),
        weight,
        comp: vec![("iron".into(), 1)],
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
    assert_eq!(want.len(), 16);
}

fn gas(region: &'static str) -> OrbitSlot {
    OrbitSlot {
        region,
        kind: OrbitKind::Gas,
        pos: [0, 128, 0],
    }
}

#[test]
fn siphon_needs_four_pipes_per_depth_and_reports_shortfall() {
    assert_eq!(entry("base:station_siphon_pipe")["fields"]["per_depth"], 4);
    assert_eq!((pipes_needed(1), pipes_needed(4)), (4, 16));
    assert_eq!(
        siphon_start(&gas("deep"), 1, 4),
        Ok(("light_gas", 400)),
        "深度 1 四段即可"
    );
    assert_eq!(
        siphon_start(&gas("deep"), 2, 5),
        Err(SiphonError::MissingPipes { missing: 3 })
    );
    assert_eq!(
        siphon_start(&gas("reef"), 2, 8),
        Ok(("fluid_noble_near", 800))
    );
    assert_eq!(
        siphon_start(&gas("near"), 1, 99),
        Err(SiphonError::NotGasOrbit)
    );
    assert_eq!(
        siphon_start(&gas("deep"), 5, 99),
        Err(SiphonError::BadDepth)
    );
    assert_eq!(
        siphon_start(&gas("deep"), 0, 99),
        Err(SiphonError::BadDepth)
    );
    let rock = OrbitSlot {
        kind: OrbitKind::Rock,
        ..gas("deep")
    };
    assert_eq!(siphon_start(&rock, 1, 4), Err(SiphonError::NotGasOrbit));
}

#[test]
fn depth_panel_lists_each_depth_fluid_and_yield() {
    let p = depth_panel("deep");
    assert_eq!(p.len(), 4);
    assert_eq!(
        p.iter().map(|r| r.per_cycle).collect::<Vec<_>>(),
        [400, 800, 1600, 3200]
    );
    assert_eq!(
        p.iter().map(|r| r.pipes).collect::<Vec<_>>(),
        [4, 8, 12, 16]
    );
    assert_eq!(p[3].fluid, "fluid_noble_deep");
    assert!(depth_panel("near").is_empty());
    let f = &entry("base:siphon_depth_panel")["fields"];
    assert_eq!((&f["depth_min"], &f["depth_max"]), (&1.into(), &4.into()));
}

#[test]
fn motor_tiers_give_4_8_12_slots_and_hint_required_tier() {
    for (t, n) in [(1u8, 4u32), (2, 8), (3, 12)] {
        assert_eq!(module_slots(t), n);
        assert_eq!(
            entry(&format!("base:lift_motor_t{t}"))["fields"]["module_slots"],
            n
        );
    }
    assert_eq!(slot_state(1, 3), SlotState::Available);
    assert_eq!(slot_state(1, 4), SlotState::NeedsMotor(2));
    assert_eq!(slot_state(2, 8), SlotState::NeedsMotor(3));
    assert_eq!(slot_state(3, 11), SlotState::Available);
    assert_eq!(slot_state(3, 12), SlotState::None);
}

#[test]
fn tower_forms_only_with_all_casings_and_cable() {
    assert_eq!(tower_check(1, 1, 1, 10, 10), Ok(()));
    assert_eq!(
        tower_check(0, 1, 0, 7, 10),
        Err(vec![Missing::Base, Missing::Inner, Missing::Cable(3)])
    );
}

#[test]
fn filter_removes_types_and_restarts_sequence() {
    let t = [ty("A", 1), ty("B", 1), ty("C", 1)];
    let all = schedule(&t, 1, &[], 22_000 * 6);
    assert_eq!(
        all.iter().map(|x| x.kind).collect::<Vec<_>>(),
        [0, 1, 2, 0, 1, 2]
    );
    // 黑名单排除 B：序列从头只含 A、C，原下标保持。
    let deny = schedule_filtered(&t, &Filter::Deny(vec![1]), 1, &[], 22_000 * 4);
    assert_eq!(
        deny.iter().map(|x| x.kind).collect::<Vec<_>>(),
        [0, 2, 0, 2]
    );
    // 白名单只留 C。
    let allow = schedule_filtered(&t, &Filter::Allow(vec![2]), 1, &[], 22_000 * 2);
    assert_eq!(allow.iter().map(|x| x.kind).collect::<Vec<_>>(), [2, 2]);
    // 全排除则没有作业。
    assert!(schedule_filtered(&t, &Filter::Allow(vec![]), 1, &[], 1_000_000).is_empty());
}

#[test]
fn booster_changes_amount_not_order_and_is_provisional() {
    assert_eq!(entry("base:lift_booster_port")["provisional"], true);
    assert_eq!(boosted_blocks(64, 0), 64);
    assert_eq!(boosted_blocks(64, 250), 80);
    let t = [ty("A", 3), ty("B", 1)];
    // 次序只由调度给出，与加成无关。
    let a: Vec<_> = schedule(&t, 1, &[], 22_000 * 8)
        .iter()
        .map(|x| x.kind)
        .collect();
    assert_eq!(a.iter().filter(|k| **k == 0).count(), 6);
}

#[test]
fn drone_dock_reports_missing_and_trophy_fires_once() {
    let d = DroneDock {
        docked: 1,
        in_flight: 2,
        required: 5,
    };
    assert_eq!(d.missing(), 2);
    assert_eq!(
        DroneDock {
            docked: 3,
            in_flight: 3,
            required: 5
        }
        .missing(),
        0
    );
    let mut t = FirstLiftTrophy::default();
    assert!(!t.on_trip_done(0));
    assert!(t.on_trip_done(64));
    assert!(!t.on_trip_done(64));
    assert_eq!(entry("base:trophy_world_first_lift")["kind"], "trigger");
}
