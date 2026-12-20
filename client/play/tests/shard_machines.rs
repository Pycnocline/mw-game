//! 工业分片接入单机：机器壳方块排在旧方块之后，放置物品与机器配方可用。
//! 只在默认的工厂特性下编译。预期数量由分片目录独立统计。
#![cfg(feature = "factory")]

use mw_play::VoxelGame;
use mw_stream::StreamConfig;
use mw_world::BlockRegistry;

fn game() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::new(7, cfg).unwrap()
}

#[test]
fn shell_blocks_follow_every_old_block_and_have_items() {
    let g = game();
    let reg = g.registry();
    let id = |n: &str| reg.lookup(n).unwrap_or_else(|| panic!("缺少方块 {n}")).0;
    // 门、床、窑炉部件都是旧表里更靠后的方块，机器壳须在它们之后。
    let last_old = ["base:bed", "base:wooden_door_upper_open"]
        .iter()
        .map(|n| id(n))
        .max()
        .unwrap();
    for n in ["base:crusher_t2", "base:shell_t1", "base:battery_t2"] {
        assert!(id(n) > last_old, "{n} 应排在旧方块之后");
    }
    // 已有的机器保持原编号位置，不被重复登记。
    assert!(id("base:crusher") < last_old);
    let items = g.items();
    for key in ["crusher_t2", "shell_t1", "battery_t2"] {
        assert!(items.id(key).is_some(), "缺少放置物品 {key}");
    }
}

#[test]
fn provisional_machine_recipes_reach_the_crusher_station() {
    let g = game();
    let n = g
        .recipes()
        .all()
        .iter()
        .filter(|r| r.id.starts_with("shardm_") && r.station == "crusher")
        .count();
    // 分片目录里压碎机配方共 140 条。
    assert_eq!(n, 140);
}
