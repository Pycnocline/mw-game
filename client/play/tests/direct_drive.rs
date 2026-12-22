//! 水车不接线缆，直接带动挨着的一台机器。
#![cfg(feature = "factory")]

mod power_support;

use mw_play::{Industry, VoxelGame};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};
use power_support::{at, game};

fn put(g: &VoxelGame, w: &mut World, pos: BlockPos, name: &str) {
    let block = g
        .registry()
        .lookup(name)
        .unwrap_or_else(|| panic!("缺少 {name}"));
    w.set_block(pos, block);
}

/// 水车在 x=5，四面有水；粉碎机放在 `machine`。跑一阵后返回做出的铜粉。
fn crushed(g: &VoxelGame, wheel: &str, kind: &str, machine: i32) -> u32 {
    let mut ind = Industry::new(g.registry()).unwrap();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    w.drain_events();
    put(g, &mut w, at(5), wheel);
    for (x, y, z) in [
        (5, 2, 1),
        (5, 0, 1),
        (5, 1, 0),
        (5, 1, 2),
        (4, 2, 1),
        (6, 2, 1),
    ] {
        put(g, &mut w, BlockPos::new(x, y, z), "base:water");
    }
    put(g, &mut w, at(machine), kind);
    if machine == 7 {
        put(g, &mut w, at(6), "base:cable_t1");
    }
    let events = w.drain_events();
    ind.apply(&w, &events);
    ind.tick(0.1);
    let ore = ind.items().id("copper_ore").unwrap();
    ind.with_machine(at(machine), |m| m.input.insert(ore.0, 8))
        .unwrap();
    for _ in 0..600 {
        ind.tick(0.1);
    }
    let dust = ind.items().id("copper_dust").unwrap();
    ind.read_machine(at(machine), |m| m.output.count(dust.0))
        .unwrap()
}

#[test]
fn a_water_wheel_runs_the_machine_it_touches() {
    let g = game();
    // 接线缆时按发电量算，一架水车带不动 20 单位的粉碎机；直接带动只看转没转。
    assert_eq!(crushed(&g, "base:waterwheel_t1", "base:crusher", 7), 0);
    assert!(crushed(&g, "base:waterwheel_t1", "base:crusher", 6) > 0);
    assert!(
        crushed(&g, "base:waterwheel_t0", "base:crusher", 6) > 0,
        "木水车"
    );
    assert_eq!(
        crushed(&g, "base:waterwheel_t1", "base:crusher", 8),
        0,
        "隔着空气带不动"
    );
}

/// 二档粉碎机要二档电：金属水车带得动，木水车带不动。一份料不分档，
/// 所以用配方档位为二的料来分辨。
#[test]
fn only_the_metal_wheel_reaches_a_tier_two_machine() {
    let g = game();
    assert!(crushed(&g, "base:waterwheel_t1", "base:crusher_t2", 6) > 0);
    assert_eq!(crushed(&g, "base:waterwheel_t0", "base:crusher_t2", 6), 0);
}

#[test]
fn a_wheel_keeps_its_own_rating_once_the_machine_is_gone() {
    let g = game();
    let mut ind = Industry::new(g.registry()).unwrap();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    w.drain_events();
    let step = |ind: &mut Industry, w: &mut World| {
        let events = w.drain_events();
        ind.apply(w, &events);
        ind.tick(0.1);
    };
    put(&g, &mut w, at(5), "base:waterwheel_t1");
    for (x, y, z) in [(5, 2, 1), (5, 0, 1), (5, 1, 0), (5, 1, 2)] {
        put(&g, &mut w, BlockPos::new(x, y, z), "base:water");
    }
    step(&mut ind, &mut w);
    let available = |ind: &Industry| ind.generator_status(at(5)).unwrap().available;
    assert_eq!(available(&ind), 6, "四格水");
    // 后放的机器同样带得动。
    put(&g, &mut w, at(6), "base:crusher");
    step(&mut ind, &mut w);
    assert_eq!(available(&ind), 30);
    w.set_block(at(6), AIR);
    step(&mut ind, &mut w);
    assert_eq!(available(&ind), 6, "机器拆掉后回到原来的出力");
}

#[test]
fn shafts_carry_the_drive_straight_and_a_gearbox_turns_it() {
    let g = game();
    // 水车在 x=5；`parts` 之后把粉碎机放在 `machine`，看水车是否给出满端口功率。
    let turns = |parts: &[(BlockPos, &str)], machine: BlockPos| {
        let mut ind = Industry::new(g.registry()).unwrap();
        let mut w = World::new();
        w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        w.insert_chunk(ChunkPos::new(1, 0, 0), Chunk::filled(AIR));
        w.drain_events();
        put(&g, &mut w, at(5), "base:waterwheel_t1");
        for (x, y, z) in [(5, 2, 1), (5, 0, 1), (5, 1, 0), (5, 1, 2)] {
            put(&g, &mut w, BlockPos::new(x, y, z), "base:water");
        }
        for &(pos, name) in parts {
            put(&g, &mut w, pos, name);
        }
        put(&g, &mut w, machine, "base:crusher");
        let events = w.drain_events();
        ind.apply(&w, &events);
        ind.tick(0.1);
        ind.generator_status(at(5)).unwrap().available == 30
    };
    let shaft = "base:drive_shaft";
    let line = [(at(6), shaft), (at(7), shaft)];
    assert!(turns(&line, at(8)), "直轴传到头");
    let bend = BlockPos::new(7, 1, 2);
    assert!(!turns(&line[..1], BlockPos::new(6, 1, 2)), "轴不拐弯");
    assert!(
        turns(&[(at(6), shaft), (at(7), "base:gearbox")], bend),
        "齿轮箱拐弯"
    );
    let long: Vec<_> = (6..23).map(|x| (at(x), shaft)).collect();
    assert!(turns(&long[..16], at(22)), "16 节带得动");
    assert!(!turns(&long, at(23)), "17 节带不动");
}

/// 粉碎机夹在两架水车中间，坐标小的那架没有水；转着的那架照样带得动。
#[test]
fn a_stopped_wheel_does_not_keep_a_turning_one_off_the_machine() {
    let g = game();
    let mut ind = Industry::new(g.registry()).unwrap();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    w.drain_events();
    put(&g, &mut w, at(5), "base:waterwheel_t1");
    put(&g, &mut w, at(6), "base:crusher");
    put(&g, &mut w, at(7), "base:waterwheel_t1");
    for (x, y, z) in [(7, 2, 1), (7, 0, 1), (7, 1, 0), (7, 1, 2)] {
        put(&g, &mut w, BlockPos::new(x, y, z), "base:water");
    }
    let events = w.drain_events();
    ind.apply(&w, &events);
    ind.tick(0.1);
    let ore = ind.items().id("copper_ore").unwrap();
    ind.with_machine(at(6), |m| m.input.insert(ore.0, 8))
        .unwrap();
    for _ in 0..600 {
        ind.tick(0.1);
    }
    let dust = ind.items().id("copper_dust").unwrap();
    let made = ind.read_machine(at(6), |m| m.output.count(dust.0));
    assert!(made.unwrap() > 0);
}
