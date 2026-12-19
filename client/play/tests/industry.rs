#![cfg(feature = "factory")]
use mw_machine::register_machine_blocks;
use mw_play::Industry;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};

fn world_with(reg: &Registry, put: &[(i32, &str)]) -> (World, Vec<WorldEvent>) {
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    for &(x, name) in put {
        world.set_block(BlockPos::new(x, 1, 1), reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    (world, events)
}

fn at(x: i32) -> BlockPos {
    BlockPos::new(x, 1, 1)
}

#[test]
fn placed_machines_run_on_game_time_and_breaking_returns_items() {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    let mut ind = Industry::new(&reg).unwrap();
    let ore = ind.items().id("copper_ore").unwrap().0;
    let dust = ind.items().id("copper_dust").unwrap().0;
    let (mut world, events) = world_with(
        &reg,
        &[
            (0, "base:generator"),
            (1, "base:cable"),
            (2, "base:crusher"),
        ],
    );
    assert!(ind.apply(&world, &events).is_empty());
    assert!(ind.is_machine(at(2)) && !ind.is_machine(at(0)));
    assert!(ind.add_fuel(at(0), "coal", 5) > 0);
    ind.with_machine(at(2), |m| m.input.insert(ore, 4)).unwrap();
    for _ in 0..200 {
        ind.tick(&world, 0.1);
    }
    let made = ind.with_machine(at(2), |m| m.output.count(dust)).unwrap();
    assert_eq!(made, 6, "两批，每批 2 矿出 3 粉");
    // 拆掉后，成品原样还出，不会消失。
    world.set_block(at(2), AIR);
    let events = world.drain_events();
    let drops = ind.apply(&world, &events);
    let back: u32 = drops
        .iter()
        .flat_map(|d| &d.items)
        .filter(|i| i.0 == dust)
        .map(|i| i.1)
        .sum();
    assert_eq!(back, 6);
    assert!(!ind.is_machine(at(2)));
}

#[test]
fn machines_already_in_a_loaded_chunk_get_entries_once() {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    let mut ind = Industry::new(&reg).unwrap();
    let mut world = World::new();
    let mut chunk = Chunk::filled(AIR);
    chunk.set(
        BlockPos::new(2, 1, 1).local(),
        reg.lookup("base:press").unwrap(),
    );
    world.insert_chunk(ChunkPos::new(0, 0, 0), chunk);
    let events = world.drain_events();
    ind.apply(&world, &events);
    assert!(ind.is_machine(at(2)));
    // 同一区块再次进入视野，机器和它的库存还是原来那台。
    let key = ind.items().id("copper_ore").unwrap().0;
    ind.with_machine(at(2), |m| m.input.insert(key, 3)).unwrap();
    ind.apply(&world, &events);
    assert_eq!(ind.with_machine(at(2), |m| m.input.count(key)), Some(3));
}

#[test]
fn game_time_follows_frame_time_not_frame_count() {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    let world = world_with(&reg, &[]).0;
    let (mut a, mut b) = (Industry::new(&reg).unwrap(), Industry::new(&reg).unwrap());
    for _ in 0..600 {
        a.tick(&world, 0.01);
    }
    b.tick(&world, 6.0);
    assert!(a.now_ms().abs_diff(b.now_ms()) <= 1);
}
