//! 工业结构（1/2）玩法验收：读分片，驱动 `industry_structures_1`。
//! 期望值按设计文档的验收样例手工推导，不取自被测实现。

use mw_content::{coverage, load_shard, shard_plan, Shard};
use mw_structure::industry_structures_1::*;
use mw_structure::{check, Blueprint, Check, PortKind};
use mw_world::{BlockDef, BlockPos, Chunk, ChunkPos, Registry, World, AIR};

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/industry-structures-1/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry(s: &Shard, id: &str) -> mw_content::ShardEntry {
    s.entries.iter().find(|e| e.id == id).unwrap().clone()
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan("industry-structures-1").unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    assert_eq!(s.entries.len(), 41);
}

#[test]
fn every_port_entry_parses_to_its_kind_and_tier() {
    for e in shard().entries.iter().filter(|e| e.id.contains("port_")) {
        let spec = parse_port(&e.id).unwrap_or_else(|| panic!("{}", e.id));
        let want = match e.fields["port"].as_str().unwrap() {
            "item_in" => PortKind::ItemIn,
            "item_out" => PortKind::ItemOut,
            "fluid_in" => PortKind::FluidIn,
            "fluid_out" => PortKind::FluidOut,
            "power" => PortKind::Power,
            "supply" => PortKind::Supply,
            _ => PortKind::Exhaust,
        };
        assert_eq!(spec.kind, want, "{}", e.id);
        assert_eq!(spec.tier, e.tier, "{}", e.id);
    }
    assert_eq!(parse_port("base:port_energy_t0"), None);
    assert_eq!(parse_port("base:shell_t1"), None);
}

#[test]
fn chamber_stations_follow_three_to_seven() {
    let s = shard();
    let ch = entry(&s, "base:smelter_chamber");
    assert_eq!(
        (
            ch.fields["segment_min"].as_u64(),
            ch.fields["segment_max"].as_u64()
        ),
        (Some(3), Some(7))
    );
    let got: Vec<_> = (2..=8).map(chamber_stations).collect();
    assert_eq!(
        got,
        [None, Some(1), Some(1), Some(2), Some(2), Some(3), None]
    );
}

#[test]
fn built_furnace_reports_segments_that_map_to_stations() {
    let mut reg = Registry::new();
    let mut def = |n: &str, t| reg.register(BlockDef::solid(n, t)).unwrap();
    let (ctl, shell, cap) = (def("base:ctl", 1), def("base:shell", 2), def("base:cap", 3));
    let bp = Blueprint::from_json(
        r#"{"id":"furnace","controllers":["base:ctl"],"cells":[],
        "telescope":{"step":[0,0,1],"min":3,"max":7,
        "cells":[{"at":[0,0,1],"blocks":["base:shell"]}],
        "tail":[{"at":[0,0,1],"blocks":["base:cap"]}]}}"#,
        &reg,
    )
    .unwrap();
    // 最少 3 节外壳加尾部 1 个封盖，共 4 个外壳格。
    assert_eq!(
        record_blueprint(&bp),
        BlankRecord {
            // 最少 3 节外壳加尾部 1 个封盖。
            shell_cells: 4,
            ports: 0,
            telescoping: true
        }
    );
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    let at = BlockPos::new(4, 4, 4);
    world.set_block(at, ctl);
    for k in 0..5 {
        world.set_block(BlockPos::new(4, 4, 5 + k), shell);
    }
    world.set_block(BlockPos::new(4, 4, 10), cap);
    let Check::Formed(f) = check(&bp, at, &world) else {
        panic!("应成形")
    };
    assert_eq!((f.segments, chamber_stations(f.segments)), (5, Some(2)));
}

#[test]
fn preheat_and_overtemp_match_design_table() {
    // 加热功率 40 单位每秒，电量按毫单位：目标 1,500 度 15 秒、耗能 600；目标 2,000 度 20 秒、耗能 800。
    let mut f = Furnace::new(1_500_000, 40);
    f.step(15_000, true);
    assert_eq!((f.temp_mdeg(), f.energy()), (1_500_000, 600_000));
    f.step(10_000, true); // 保温 10 秒，每秒 10
    assert_eq!(f.energy(), 700_000);
    let mut g = Furnace::new(2_000_000, 40);
    g.step(20_000, true);
    assert_eq!((g.temp_mdeg(), g.energy()), (2_000_000, 800_000));
    // 超温 500 度减 10%：10 秒变 9 秒；超 1,500 度以上封顶减 30%。
    assert_eq!(overtemp_duration_ms(10_000, 1_500_000, 1_500_000), 10_000);
    assert_eq!(overtemp_duration_ms(10_000, 1_500_000, 2_000_000), 9_000);
    assert_eq!(overtemp_duration_ms(10_000, 1_000_000, 4_500_000), 7_000);
}

#[test]
fn power_loss_cools_fifty_degrees_a_second_and_resumes() {
    let mut f = Furnace::new(2_000_000, 40);
    f.step(24_000, true);
    f.step(4_000, false); // 第 24 至 28 秒断电
    assert_eq!(f.temp_mdeg(), 1_800_000);
    f.step(2_000, true); // 回升到 2,000 度只需 2 秒
    assert_eq!(f.temp_mdeg(), 2_000_000);
    let mut h = Furnace::new(2_000_000, 40);
    h.step(24_000, true);
    h.step(12_000, false);
    assert_eq!(h.temp_mdeg(), 1_400_000);
    h.step(1_000, true);
    assert_eq!(h.temp_mdeg(), 1_500_000);
}

#[test]
fn stepping_in_slices_gives_the_same_state() {
    let run = |slice: u64| {
        let mut f = Furnace::new(2_000_000, 40);
        let mut t = 0;
        while t < 42_000 {
            let powered = !(24_000..36_000).contains(&t);
            f.step(slice, powered);
            t += slice;
        }
        (f.temp_mdeg(), f.energy())
    };
    assert_eq!(run(100), run(1_000));
    assert_eq!(run(100), run(6_000));
}

#[test]
fn cooler_takes_five_seconds_and_thirty_ml_per_ingot() {
    let s = shard();
    for t in 2..=4 {
        let c = entry(&s, &format!("base:cooler_t{t}"));
        assert_eq!(c.fields["ms_per_ingot"], 5000);
        assert_eq!(c.fields["recipes"][0]["inputs"][0][1], 30);
    }
    assert!(is_hot_ingot(2_000_000) && !is_hot_ingot(1_999_000));
    // 4 块热锭、冷却液 100 毫升：只够 3 块，耗 90 毫升、15 秒。
    let out = cool(4, 100);
    assert_eq!(
        (out.cooled, out.coolant_ml, out.duration_ms),
        (3, 90, 15_000)
    );
    assert_eq!(cool(2, 1_000).cooled, 2);
}

#[test]
fn energy_face_and_start_blocks() {
    assert!(energy_face_overvoltage(2, 3));
    assert!(!energy_face_overvoltage(3, 3));
    let b = start_block(Some("耐火砖"), 10, 1).unwrap();
    assert_eq!(b.reason(), "缺耐火砖");
    assert_eq!(start_block(None, 0, 1), Some(StartBlock::ExhaustFull));
    assert_eq!(start_block(None, 1, 1), None);
}
