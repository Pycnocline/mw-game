//! 工业结构（2/2）玩法验收：读分片，驱动 `industry_structures_2`。
//! 期望值按设计文档与 Issue 说明列手工推导，不取自被测实现。

use mw_content::{coverage, load_shard, shard_plan, Shard, ShardEntry};
use mw_structure::industry_structures_2::*;
use mw_structure::{Blueprint, Facing};
use mw_world::{BlockDef, BlockPos, Registry};

fn shard() -> Shard {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../mw-content/data/shards/industry-structures-2/shard.json"
    );
    load_shard(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn entry(s: &Shard, id: &str) -> ShardEntry {
    s.entries.iter().find(|e| e.id == id).unwrap().clone()
}

#[test]
fn shard_covers_plan_exactly() {
    let s = shard();
    let cov = coverage(&s, &shard_plan("industry-structures-2").unwrap());
    assert!(cov.missing.is_empty(), "{:?}", cov.missing);
    assert!(cov.extra.is_empty(), "{:?}", cov.extra);
    // 厂房化后洁净室不再是固定蓝图，少 1 条。
    assert_eq!(s.entries.len(), 19);
}

#[test]
fn eleven_blueprints_map_to_their_controller_ranges() {
    let s = shard();
    let bps: Vec<_> = s
        .entries
        .iter()
        .filter(|e| e.id.starts_with("base:blueprint_"))
        .collect();
    assert_eq!(bps.len(), 11);
    // 设计文档 2.1 节：冶炼炉 t1–t4 共 4 种，束能腔 t4–t7 共 4 种，成型族 t2–t6 共 5 种。
    assert_eq!(
        controllers_of("base:blueprint_smelter"),
        [
            "base:smelter_controller_t1",
            "base:smelter_controller_t2",
            "base:smelter_controller_t3",
            "base:smelter_controller_t4"
        ]
    );
    assert_eq!(controllers_of("base:blueprint_beam").len(), 4);
    assert_eq!(controllers_of("base:blueprint_forming").len(), 5);
    assert!(controllers_of("base:blueprint_unknown").is_empty());
    for e in bps {
        let ids = controllers_of(&e.id);
        let (lo, hi) = (
            e.fields["controller_tier_min"].as_u64().unwrap(),
            e.fields["controller_tier_max"].as_u64().unwrap(),
        );
        assert_eq!(ids.len() as u64, hi - lo + 1, "{}", e.id);
        assert!(ids[0].starts_with(e.fields["controller_prefix"].as_str().unwrap()));
    }
}

#[test]
fn blueprint_projects_into_the_world_in_every_facing() {
    let mut reg = Registry::new();
    let mut def = |n: &str, t| reg.register(BlockDef::solid(n, t)).unwrap();
    let (shell, cap) = (def("base:shell", 2), def("base:cap", 3));
    def("base:ctl", 1);
    let bp = Blueprint::from_json(
        r#"{"id":"furnace","controllers":["base:ctl"],"cells":[{"at":[0,-1,0],"blocks":["base:shell"]}],
        "telescope":{"step":[0,0,1],"min":3,"max":7,
        "cells":[{"at":[0,0,1],"blocks":["base:shell"]}],
        "tail":[{"at":[0,0,1],"blocks":["base:cap"]}]}}"#,
        &reg,
    )
    .unwrap();
    let at = BlockPos::new(10, 10, 10);
    // 5 节：1 个底格 + 5 个炉膛 + 1 个封盖。朝北时炉膛沿 z 轴增长，封盖在 z = 16。
    let p = preview(&bp, at, Facing::North, 5);
    assert_eq!(p.len(), 7);
    assert_eq!(p.last().unwrap().pos, BlockPos::new(10, 10, 16));
    assert_eq!(p.last().unwrap().allowed, vec![cap]);
    assert_eq!(p[0].allowed, vec![shell]);
    // 节数被限制在 3 到 7：请求 9 节按 7 节算，请求 1 节按 3 节算。
    assert_eq!(preview(&bp, at, Facing::North, 9).len(), 9);
    assert_eq!(preview(&bp, at, Facing::East, 1).len(), 5);
    // 朝东时 (x, y, z) 旋转为 (-z, y, x)，封盖落在 x = 10 - 6 = 4。
    let east = preview(&bp, at, Facing::East, 5);
    assert!(east.iter().all(|c| c.pos.z == 10) && east.iter().any(|c| c.pos.x == 4));
}

#[test]
fn liners_cap_the_furnace_temperature() {
    let s = shard();
    for (t, deg) in [(1u8, 2_000u32), (2, 3_000), (3, 4_500)] {
        let e = entry(&s, &format!("base:liner_t{t}"));
        assert_eq!(e.fields["max_mdeg"], deg * 1000);
        assert_eq!(liner_max_mdeg(t), Some(deg * 1000));
        assert_eq!(e.fields["batches_per_brick"], 20);
    }
    assert_eq!(liner_max_mdeg(0), None);
    assert_eq!(liner_max_mdeg(4), None);
    // 二级炉衬，配方 1,500 度：目标 1,500 与 3,000 度合法，1,400 与 3,001 度不合法。
    assert_eq!(check_target(2, 1_500_000, 1_500_000), Ok(1_500_000));
    assert_eq!(check_target(2, 1_500_000, 3_000_000), Ok(3_000_000));
    assert_eq!(
        check_target(2, 1_500_000, 1_400_000),
        Err(TargetError::BelowRecipe)
    );
    assert_eq!(
        check_target(2, 1_500_000, 3_001_000),
        Err(TargetError::AboveLiner)
    );
    // 一级炉衬做不了 2,500 度的配方。
    assert_eq!(
        check_target(1, 2_500_000, 2_500_000),
        Err(TargetError::RecipeAboveLiner)
    );
    assert_eq!(
        check_target(9, 1_000_000, 1_000_000),
        Err(TargetError::NoLiner)
    );
}

#[test]
fn brick_is_taken_on_batches_one_twenty_one_and_a_missing_brick_blocks() {
    // 设计文档验收样例：耗材口只有 1 块砖，下单 30 批。
    let mut wear = LinerWear::default();
    let mut bricks = 1u64;
    for n in 1..=20 {
        assert_eq!(wear.try_start(&mut bricks), Ok(n));
        assert_eq!(bricks, 0);
    }
    assert_eq!(wear.try_start(&mut bricks), Err(MissingBrick));
    assert_eq!(MissingBrick.reason(), "缺耐火砖");
    assert_eq!(wear.started(), 20);
    bricks += 1;
    assert_eq!(wear.try_start(&mut bricks), Ok(21));
    assert_eq!(bricks, 0);
    // 第 41 批再扣一次：共 3 块砖支撑 41 至 60 批前的全部开工。
    let (mut w, mut b) = (LinerWear::default(), 3u64);
    for _ in 0..60 {
        w.try_start(&mut b).unwrap();
    }
    assert_eq!(b, 0);
    assert!(w.try_start(&mut b).is_err());
}

#[test]
fn coal_is_a_mineral_with_hardness_two() {
    let s = shard();
    let coal = entry(&s, "material:coal");
    assert_eq!(coal.kind, "material");
    assert_eq!(coal.fields["hardness"], 2);
    assert_eq!(coal.fields["processing_tier"], 0);
    assert_eq!(coal.fields["conductive"], false);
    assert_eq!(coal.fields["forms"], serde_json::json!(["powder", "fines"]));
    // 硬度 2 的系数为 70%：基准 4 秒变 2.8 秒。
    assert_eq!(process_ms(4_000, 2), 2_800);
}

#[test]
fn coolant_use_and_warm_water_return() {
    let s = shard();
    let c = entry(&s, "base:coolant");
    assert_eq!(
        (
            c.fields["cooler_ml_per_ingot"].as_u64(),
            c.fields["room_ml_per_s"].as_u64()
        ),
        (Some(30), Some(10))
    );
    assert_eq!(c.fields["returns_as"], "base:warm_water");
    assert_eq!(entry(&s, "base:warm_water").fields["recyclable"], true);
    assert_eq!(cooler_coolant_ml(4), 120);
    // 机房 12 秒耗 120 毫升；按 100 毫秒累计与一次累计结果一致。
    assert_eq!(room_coolant_ml(12_000), 120);
    assert_eq!(room_coolant_ml(100), 1);
    assert_eq!(room_coolant_ml(99), 0);
}

#[test]
fn soot_and_brick_entries_point_to_their_ports() {
    let s = shard();
    assert_eq!(entry(&s, "base:soot").fields["port"], "exhaust");
    let brick = entry(&s, "base:refractory_brick");
    assert_eq!(
        (
            brick.fields["port"].as_str(),
            brick.fields["batches_per_brick"].as_u64()
        ),
        (Some("supply"), Some(20))
    );
}
