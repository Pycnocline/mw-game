//! 随地形出力的电力分片：水车数周围的水。
#![cfg(feature = "factory")]

mod power_support;

use mw_play::{Industry, VoxelGame};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};
use power_support::{at, game};

fn world() -> World {
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    w.drain_events();
    w
}

fn put(g: &VoxelGame, w: &mut World, pos: BlockPos, name: &str) {
    w.set_block(
        pos,
        g.registry()
            .lookup(name)
            .unwrap_or_else(|| panic!("缺少 {name}")),
    );
}

fn output(ind: &Industry, x: i32) -> u64 {
    ind.generator_status(at(x)).unwrap().available
}

/// 把水车放在 `x`，周围放 `water` 格水，返回运行态与世界。
fn wheel_with_water(g: &VoxelGame, block: &str, water: usize) -> (Industry, World) {
    let mut ind = Industry::new(g.registry()).unwrap();
    let mut w = world();
    put(g, &mut w, at(5), block);
    let around = [
        (4, 1, 1),
        (6, 1, 1),
        (5, 2, 1),
        (5, 0, 1),
        (5, 1, 0),
        (5, 1, 2),
        (4, 2, 1),
        (6, 2, 1),
    ];
    for &(x, y, z) in around.iter().take(water) {
        put(g, &mut w, BlockPos::new(x, y, z), "base:water");
    }
    let events = w.drain_events();
    ind.apply(&w, &events);
    ind.tick(0.1);
    (ind, w)
}

#[test]
fn waterwheel_output_follows_the_water_around_it() {
    let g = game();
    let (dry, _) = wheel_with_water(&g, "base:waterwheel_t1", 0);
    assert_eq!(output(&dry, 5), 0, "没有水不出力");
    let (wet, _) = wheel_with_water(&g, "base:waterwheel_t1", 4);
    assert_eq!(output(&wet, 5), 6, "每格水 1.5 单位，四格 6");
    let (full, _) = wheel_with_water(&g, "base:waterwheel_t1", 8);
    assert_eq!(output(&full, 5), 12);
}

#[test]
fn waterwheel_follows_water_added_and_removed_later() {
    let g = game();
    let (mut ind, mut w) = wheel_with_water(&g, "base:waterwheel_t1", 2);
    assert_eq!(output(&ind, 5), 3);
    put(&g, &mut w, BlockPos::new(5, 1, 0), "base:water");
    let events = w.drain_events();
    ind.apply(&w, &events);
    ind.tick(0.1);
    assert_eq!(output(&ind, 5), 4);
    w.set_block(BlockPos::new(4, 1, 1), AIR);
    let events = w.drain_events();
    ind.apply(&w, &events);
    ind.tick(0.1);
    assert_eq!(output(&ind, 5), 3);
}

#[test]
fn waterwheel_charges_a_battery_over_a_cable() {
    let g = game();
    let mut ind = Industry::new(g.registry()).unwrap();
    let mut w = world();
    put(&g, &mut w, at(3), "base:waterwheel_t1");
    put(&g, &mut w, at(4), "base:cable_t1");
    put(&g, &mut w, at(5), "base:battery");
    for p in [
        (3, 2, 1),
        (3, 0, 1),
        (3, 1, 0),
        (3, 1, 2),
        (2, 1, 1),
        (2, 2, 1),
        (2, 0, 1),
        (3, 2, 2),
    ] {
        put(&g, &mut w, BlockPos::new(p.0, p.1, p.2), "base:water");
    }
    let events = w.drain_events();
    ind.apply(&w, &events);
    for _ in 0..100 {
        ind.tick(0.1);
    }
    // 十秒，每秒 12 单位，存入 120 单位。
    let stored = ind.storage_status(at(5)).unwrap().stored;
    assert_eq!(stored, 120_000);
}
