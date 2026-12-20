//! 电力分片接线：分片里的发电机、储能柜与线缆放下后并入电网，能带动机器、烧废料、存电。
#![cfg(feature = "factory")]

use mw_play::{Industry, VoxelGame};
use mw_save::{SaveError, StateStore};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, World, WorldEvent, AIR};
use std::collections::HashMap;

fn game() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::new(7, cfg).unwrap()
}

fn at(x: i32) -> BlockPos {
    BlockPos::new(x, 1, 1)
}

fn row(g: &VoxelGame, put: &[(i32, &str)]) -> (World, Vec<WorldEvent>) {
    let reg = g.registry();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    for &(x, name) in put {
        world.set_block(
            at(x),
            reg.lookup(name).unwrap_or_else(|| panic!("缺少 {name}")),
        );
    }
    let events = world.drain_events();
    (world, events)
}

fn crushed(ind: &mut Industry, fuel_block: i32, fuel: &str) -> u32 {
    let ore = ind.items().id("copper_ore").unwrap().0;
    let dust = ind.items().id("copper_dust").unwrap().0;
    assert!(
        ind.add_fuel(at(fuel_block), fuel, 60) > 0,
        "{fuel} 应能装进发电机"
    );
    ind.with_machine(at(3), |m| m.input.insert(ore, 4)).unwrap();
    for _ in 0..200 {
        ind.tick(0.1);
    }
    ind.with_machine(at(3), |m| m.output.count(dust)).unwrap()
}

#[test]
fn shard_incinerator_burns_waste_and_powers_a_machine() {
    let g = game();
    let mut ind = Industry::new(g.registry()).unwrap();
    let (world, events) = row(
        &g,
        &[
            (0, "base:incinerator_t1"),
            (1, "base:cable_t1"),
            (2, "base:cable_t1"),
            (3, "base:crusher"),
        ],
    );
    ind.apply(&world, &events);
    assert!(ind.is_generator(at(0)));
    // 煤不是废料，焚烧炉只收可燃废料。
    assert_eq!(ind.add_fuel(at(0), "coal", 5), 0);
    assert!(crushed(&mut ind, 0, "straw") > 0, "供电后压碎机应有产出");
}

#[test]
fn shard_generator_t2_registers_with_its_output_and_takes_fuel() {
    let g = game();
    let mut ind = Industry::new(g.registry()).unwrap();
    let (world, events) = row(&g, &[(0, "base:generator_t2")]);
    ind.apply(&world, &events);
    assert_eq!(ind.generator_status(at(0)).map(|v| v.max_output), Some(90));
    assert!(ind.add_fuel(at(0), "coal", 1) > 0);
}

#[test]
fn transformer_lets_a_tier2_generator_feed_a_tier1_machine() {
    let g = game();
    let mut ind = Industry::new(g.registry()).unwrap();
    let (world, events) = row(
        &g,
        &[
            (0, "base:generator_t2"),
            (1, "base:cable_t2"),
            (2, "base:transformer_t2"),
            (3, "base:cable_t1"),
            (4, "base:crusher"),
        ],
    );
    ind.apply(&world, &events);
    let ore = ind.items().id("copper_ore").unwrap().0;
    let dust = ind.items().id("copper_dust").unwrap().0;
    assert!(ind.add_fuel(at(0), "coal", 5) > 0);
    ind.with_machine(at(4), |m| m.input.insert(ore, 4)).unwrap();
    for _ in 0..200 {
        ind.tick(0.1);
    }
    let made = ind.with_machine(at(4), |m| m.output.count(dust)).unwrap();
    assert!(made > 0, "变压后一级压碎机应有产出");
    // 拆掉变压器后线路分段，压碎机再进料也不会有新产出。
    let mut world = world;
    world.set_block(at(2), AIR);
    let events = world.drain_events();
    ind.apply(&world, &events);
    ind.with_machine(at(4), |m| m.input.insert(ore, 4)).unwrap();
    for _ in 0..200 {
        ind.tick(0.1);
    }
    assert_eq!(
        ind.with_machine(at(4), |m| m.output.count(dust)),
        Some(made)
    );
}

#[test]
fn without_the_transformer_the_tier1_machine_gets_nothing() {
    let g = game();
    let mut ind = Industry::new(g.registry()).unwrap();
    let (world, events) = row(
        &g,
        &[
            (0, "base:generator_t2"),
            (1, "base:cable_t2"),
            (3, "base:cable_t1"),
            (4, "base:crusher"),
        ],
    );
    ind.apply(&world, &events);
    let ore = ind.items().id("copper_ore").unwrap().0;
    let dust = ind.items().id("copper_dust").unwrap().0;
    assert!(ind.add_fuel(at(0), "coal", 5) > 0);
    ind.with_machine(at(4), |m| m.input.insert(ore, 4)).unwrap();
    for _ in 0..200 {
        ind.tick(0.1);
    }
    assert_eq!(ind.with_machine(at(4), |m| m.output.count(dust)), Some(0));
}

#[derive(Default)]
struct Mem(HashMap<String, Vec<u8>>);

impl StateStore for Mem {
    fn read_state(&mut self, d: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(d).cloned())
    }
    fn write_state(&mut self, d: &str, b: &[u8]) -> Result<(), SaveError> {
        self.0.insert(d.to_string(), b.to_vec());
        Ok(())
    }
}

#[test]
fn shard_generator_fuel_survives_a_save_round_trip() {
    let g = game();
    let put = [
        (0, "base:generator_t2"),
        (1, "base:cable_t2"),
        (2, "base:crusher"),
    ];
    let mut ind = Industry::new(g.registry()).unwrap();
    let (world, events) = row(&g, &put);
    ind.apply(&world, &events);
    assert!(ind.add_fuel(at(0), "coal", 4) > 0);
    let before = ind.generator_status(at(0)).unwrap().fuel;
    assert!(before > 0);
    let mut store = Mem::default();
    assert!(ind.save_state(&mut store).is_empty());
    let mut back = Industry::new(g.registry()).unwrap();
    // 存档先读，等方块到位后才认领。
    assert!(back.load_state(&mut store).is_empty());
    back.apply(&world, &events);
    assert_eq!(back.generator_status(at(0)).unwrap().fuel, before);
}
