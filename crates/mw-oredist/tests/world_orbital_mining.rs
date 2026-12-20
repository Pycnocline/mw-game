//! Group `world-orbital-mining`: shard coverage, trip timing, drill bit accrual and
//! the distance panel. Expected numbers are derived from the catalog description.

use mw_oredist::orbital::{trip_ms, ClumpType};
use mw_oredist::world_orbital_mining::*;
use serde_json::Value;
use std::collections::BTreeSet;

const GROUP: &str = "world-orbital-mining";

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

fn ty(name: &str, range: (u32, u32), weight: u32, comp: &[(&str, u32)]) -> ClumpType {
    ClumpType {
        name: name.into(),
        range,
        weight,
        comp: comp.iter().map(|(n, w)| ((*n).into(), *w)).collect(),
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
    assert_eq!(want.len(), 17);
}

#[test]
fn collector_distance_trip_time_and_blocks() {
    let f = &entry("base:lift_collector")["fields"];
    assert_eq!(
        (&f["distance_min"], &f["distance_max"]),
        (&1.into(), &100.into())
    );
    assert_eq!(f["blocks_per_trip"], 64);
    assert_eq!(f["stations"], 1);
    assert!(!distance_valid(0) && distance_valid(1) && distance_valid(100) && !distance_valid(101));
    // 2d + 20 秒：d=1 为 22 秒，d=100 为 220 秒，d=30 为 80 秒。
    assert_eq!(trip_ms(1), 22_000);
    assert_eq!(trip_ms(100), 220_000);
    assert_eq!(trip_ms(30), 80_000);
    // 每个采集模块 1 个工位；每个模块槽装一个模块。
    assert_eq!((stations(0), stations(3)), (0, 3));
    assert_eq!(
        entry("base:lift_module_slot")["fields"]["modules_per_slot"],
        1
    );
    assert_eq!((modules_fitted(4, 6), modules_fitted(4, 2)), (4, 2));
}

#[test]
fn station_run_collects_64_blocks_per_trip() {
    let t = [ty("P", (1, 100), 1, &[("iron", 1)])];
    // d=39：往返 98 秒。300 秒内完成 3 趟（98、196、294），带回 192 块。
    let s = run_station(&t, 39, &[], 300_000);
    assert_eq!(trip_ms(39), 98_000);
    assert_eq!(s.trips.len(), 3);
    assert_eq!(s.blocks, 192);
    assert_eq!(s.trips[2].end_ms, 294_000);
    // 未到整趟结束的时刻不计入。
    assert_eq!(run_station(&t, 39, &[], 97_999).blocks, 0);
    // 超出范围的距离无候选，没有作业。
    assert!(run_station(&t, 101, &[], 1_000_000).trips.is_empty());
}

#[test]
fn drill_bit_every_eight_trips_with_remainder() {
    let e = entry("base:item_drill_bit");
    assert_eq!(e["fields"]["trips_per_unit"], 8);
    for (trips, bits, rem) in [
        (0, 0, 0),
        (7, 0, 7),
        (8, 1, 0),
        (15, 1, 7),
        (16, 2, 0),
        (20, 2, 4),
    ] {
        assert_eq!(
            (drill_bits_used(trips), drill_bit_remainder(trips)),
            (bits, rem)
        );
    }
    // d=1 每趟 22 秒，176 秒正好 8 趟，消耗 1 个；少 1 毫秒还是 7 趟。
    let t = [ty("P", (1, 100), 1, &[])];
    let s = run_station(&t, 1, &[], 176_000);
    assert_eq!((s.trips.len(), s.bits_used, s.bit_remainder), (8, 1, 0));
    let s = run_station(&t, 1, &[], 175_999);
    assert_eq!((s.trips.len(), s.bits_used, s.bit_remainder), (7, 0, 7));
}

#[test]
fn panel_lists_candidates_shares_and_composition() {
    let t = [
        ty("A", (1, 40), 3, &[("iron", 60), ("tin", 40)]),
        ty("B", (30, 100), 1, &[("gold", 100)]),
        ty("C", (30, 100), 0, &[("lead", 100)]),
    ];
    // d=35：A、B 都适用，C 权重 0 不列出。比例 3:1，即 750、250。
    let p = panel(&t, 35);
    assert_eq!(p.iter().map(|c| c.index).collect::<Vec<_>>(), [0, 1]);
    assert_eq!(
        p.iter().map(|c| c.share_permille).collect::<Vec<_>>(),
        [750, 250]
    );
    assert_eq!(
        p[0].comp,
        vec![("iron".to_string(), 60), ("tin".into(), 40)]
    );
    // d=10 只有 A，比例 1000；d=70 只有 B。
    assert_eq!(
        panel(&t, 10)
            .iter()
            .map(|c| c.share_permille)
            .collect::<Vec<_>>(),
        [1000]
    );
    assert_eq!(panel(&t, 70)[0].name, "B");
    // 非法距离没有候选。
    assert!(panel(&t, 0).is_empty() && panel(&t, 101).is_empty());
}

#[test]
fn clump_ids_map_to_items_and_materials() {
    for (i, s) in ["a", "b", "c", "d"].into_iter().enumerate() {
        assert_eq!(
            chunk_item_id(i),
            Some(format!("base:item_ore_chunk_clump_{s}").as_str())
        );
        assert_eq!(
            material_item_id(i),
            Some(format!("base:mat_clump_{s}").as_str())
        );
        assert_eq!(entry(&format!("base:item_ore_chunk_clump_{s}"))["tier"], 3);
    }
    assert_eq!((chunk_item_id(4), material_item_id(4)), (None, None));
}
