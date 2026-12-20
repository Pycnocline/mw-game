//! 世界与采掘 · 远行舱通行、燃料预览与货运节拍验收（#761）。期望值由说明列与设计文档例子推导。

use mw_gates::access::{AccessError, Clearance, FuelCheck, Launcher};
use mw_gates::world_region_access::*;
mod json_lite;
use json_lite::Json as Value;
use std::collections::BTreeSet;
use std::path::Path;

const GROUP: &str = "world-region-access";

fn read(rel: &str) -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    Value::parse(&std::fs::read_to_string(p).unwrap())
}

fn entry(id: &str) -> Value {
    let v = read(&format!("../mw-content/data/shards/{GROUP}/shard.json"));
    assert_eq!(v["group"], GROUP);
    v["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap()
        .clone()
}

#[test]
fn shard_ids_equal_plan() {
    let ids = |v: &Value| -> BTreeSet<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_str().unwrap().to_owned())
            .collect()
    };
    let plan = read("../mw-content/data/shard-plan.json");
    let want = ids(&plan[GROUP]);
    let shard = read(&format!("../mw-content/data/shards/{GROUP}/shard.json"));
    let have: BTreeSet<String> = shard["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(want.len(), 33);
    assert_eq!(have, want);
}

#[test]
fn capsule_suffix_is_energy_level_and_gates_regions() {
    for (suffix, level) in [(2u8, 1u8), (3, 2), (4, 3)] {
        let e = entry(&format!("base:capsule_t{suffix}"));
        assert_eq!(e["tier"], suffix);
        assert_eq!(e["fields"]["ship_level"], level);
        assert_eq!(e["fields"]["required_energy_level"], suffix);
        assert_eq!(ship_level_of_tier(suffix), Some(level));
        assert_eq!(required_energy_level(level), suffix);
    }
    assert_eq!(ship_level_of_tier(1), None);
    assert_eq!(ship_level_of_tier(5), None);
    // 1 级舱去远外域：不足，提示需要 2 级；能去近外域与本土。
    let denied = try_travel(1, "far").unwrap();
    assert_eq!(denied, Err(AccessError::InsufficientClearance { need: 2 }));
    assert_eq!(
        denial_text(denied.unwrap_err()),
        "通行等级不足，需要 2 级远行舱"
    );
    assert_eq!(try_travel(1, "near"), Some(Ok(())));
    assert_eq!(try_travel(1, "home"), Some(Ok(())));
    assert_eq!(try_travel(2, "far"), Some(Ok(())));
    assert_eq!(
        try_travel(2, "deep").unwrap().unwrap_err(),
        AccessError::InsufficientClearance { need: 3 }
    );
    assert_eq!(try_travel(3, "deep"), Some(Ok(())));
    assert_eq!(try_travel(3, "moon"), None);
    assert_eq!(region_clearance("near"), Some(Clearance(1)));
}

#[test]
fn hull_specialty_comes_from_clearance_l_minus_one() {
    for (suffix, region, clearance) in [(2u8, "home", 0u8), (3, "near", 1), (4, "far", 2)] {
        let e = entry(&format!("base:capsule_hull_t{suffix}"));
        let level = suffix - 1;
        assert_eq!(specialty_source_level(level), Some(clearance));
        assert_eq!(e["fields"]["specialty_source_clearance"], clearance);
        assert_eq!(e["fields"]["specialty_source_region"], region);
        assert_eq!(region_clearance(region), Some(Clearance(clearance)));
    }
    assert!(entry("base:capsule_hull_t2")["fields"]["specialty_material"].is_null());
    assert_eq!(
        entry("base:capsule_hull_t3")["fields"]["specialty_material"],
        "base:mat_titanium"
    );
    assert_eq!(
        entry("base:capsule_hull_t4")["fields"]["specialty_material"],
        "base:mat_tungsten"
    );
    // 钛、钨在各自区域产出，与壳体一致。
    assert_eq!(entry("base:ore_titanium")["fields"]["region"], "near");
    assert_eq!(entry("base:ore_tungsten")["fields"]["region"], "far");
    assert_eq!(specialty_source_level(0), None);
}

#[test]
fn cargo_steps_and_round_trip_fuel_preview() {
    for t in 2..=4 {
        assert_eq!(
            entry(&format!("base:capsule_cargo_t{t}"))["fields"]["cargo_step"],
            100
        );
    }
    assert_eq!([0, 1, 100, 101, 250].map(cargo_steps), [0, 1, 1, 2, 3]);
    // 2 航段：载货 250 份去程 2×(40+30)=140，空载返程 2×40=80。
    assert_eq!(round_trip_fuel(2, 250), (140, 80));
    assert_eq!(round_trip_fuel(2, 100).0, 100);
    assert_eq!(round_trip_fuel(2, 101).0, 120);
    assert_eq!(preview(220, 2, 250), FuelCheck::Enough);
    assert_eq!(
        preview(200, 2, 250),
        FuelCheck::ShortForReturn { missing: 20 }
    );
    assert_eq!(preview(139, 2, 250), FuelCheck::ShortForOutbound);
}

#[test]
fn first_trip_lands_on_default_then_selected_beacon() {
    let beacons = [7u64, 9];
    assert_eq!(landing_for_trip(false, 1, &beacons, Some(9)), 1);
    assert_eq!(landing_for_trip(true, 1, &beacons, Some(9)), 9);
    assert_eq!(landing_for_trip(true, 1, &beacons, Some(8)), 1);
    assert_eq!(landing_for_trip(true, 1, &beacons, None), 1);
}

#[test]
fn launcher_data_matches_description() {
    let e = entry("base:cargo_launcher");
    assert_eq!(e["tier"], 4);
    assert_eq!(e["fields"]["period_ms"], 600_000);
    assert_eq!(e["fields"]["capacity"], 400);
    assert_eq!(e["fields"]["flight_ms_per_segment"], 60_000);
    assert_eq!(e["fields"]["power_draw"], 0);
    let l = Launcher::default();
    assert_eq!((l.period_ms, l.capacity), (600_000, 400));
}

#[test]
fn cargo_line_follows_design_timetable() {
    // 远外域 2 航段，每 2 秒产出 1 块，第 0 秒起算，本土仓容充足。
    let l = Launcher::default();
    let before = run_line(&l, 2, 2_000, 599_999);
    assert!(before.pods.is_empty());
    assert_eq!(before.stock, 299);

    let at600 = run_line(&l, 2, 2_000, 600_000);
    let p = at600.pods[0];
    assert_eq!(
        (p.cargo, p.depart_ms, p.arrive_ms, p.fuel),
        (300, 600_000, 720_000, 140)
    );
    assert_eq!(at600.stock, 0);
    assert_eq!(settle(&at600.pods, 600_000, u64::MAX).in_transit(), 300);

    let at720 = settle(&at600.pods, 720_000, u64::MAX);
    assert_eq!((at720.delivered, at720.in_transit()), (300, 0));

    let at1200 = run_line(&l, 2, 2_000, 1_200_000);
    assert_eq!(at1200.pods.len(), 2);
    assert_eq!(
        (
            at1200.pods[1].cargo,
            at1200.pods[1].depart_ms,
            at1200.pods[1].arrive_ms
        ),
        (300, 1_200_000, 1_320_000)
    );

    // 第 1500 秒：入库 600、存货 150，与步长无关。
    let at1500 = run_line(&l, 2, 2_000, 1_500_000);
    let ledger = settle(&at1500.pods, 1_500_000, u64::MAX);
    assert_eq!(
        (ledger.delivered, ledger.flying, ledger.docked),
        (600, 0, 0)
    );
    assert_eq!(at1500.stock, 150);
    let again = run_line(&l, 2, 2_000, 1_500_000);
    assert_eq!(again, at1500);
}

#[test]
fn full_receiver_docks_pods_without_losing_cargo() {
    let l = Launcher::default();
    let line = run_line(&l, 2, 2_000, 1_320_000);
    // 接收台只剩 350 份空间：第 1 舱（300）入库，第 2 舱（300）停靠，仍计在途。
    let s = settle(&line.pods, 1_320_000, 350);
    assert_eq!((s.delivered, s.flying, s.docked), (300, 0, 300));
    assert_eq!(s.in_transit(), 300);
    // 第 2 舱到达前：它仍在飞行。
    let early = settle(&line.pods, 1_319_999, 350);
    assert_eq!((early.delivered, early.flying, early.docked), (300, 300, 0));
    // 腾出空间后入库。
    let freed = settle(&line.pods, 1_320_000, 600);
    assert_eq!((freed.delivered, freed.in_transit()), (600, 0));
}

#[test]
fn launcher_caps_capacity_and_skips_empty_cycles() {
    let l = Launcher::default();
    // 每 1 秒产 1 块：第 600 秒存货 600，只发 400，余 200；下个节拍 200+600=800 再发 400。
    let line = run_line(&l, 1, 1_000, 1_200_000);
    assert_eq!(
        line.pods.iter().map(|c| c.cargo).collect::<Vec<_>>(),
        [400, 400]
    );
    assert_eq!(line.stock, 1_200 - 800);
    assert_eq!(line.pods[0].arrive_ms, 660_000);
    assert!(run_line(&l, 2, 0, 3_000_000).pods.is_empty());
}
