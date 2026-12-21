//! 电力分片接线：分片里的发电机、储能柜与线缆放下后并入电网，能带动机器、烧废料、存电。
#![cfg(feature = "factory")]

mod power_support;

use mw_play::Industry;
use mw_world::AIR;
use power_support::{at, game, row, Mem};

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
fn combustion_chamber_t3_is_a_tier3_source_that_takes_coal() {
    let g = game();
    let mut ind = Industry::new(g.registry()).unwrap();
    let (world, events) = row(&g, &[(0, "base:combustion_chamber_controller_t3")]);
    ind.apply(&world, &events);
    assert_eq!(ind.generator_status(at(0)).map(|v| v.max_output), Some(270));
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

#[test]
fn energy_ports_carry_power_like_a_wide_cable() {
    let g = game();
    let mut ind = Industry::new(g.registry()).unwrap();
    // 一级宽 1 能量口上限 30，一级宽 4 为 120，都是一级线路。
    let (world, events) = row(
        &g,
        &[
            (0, "base:incinerator_t1"),
            (1, "base:energy_port_t1_w1"),
            (2, "base:energy_port_t1_w4"),
            (3, "base:crusher"),
        ],
    );
    ind.apply(&world, &events);
    assert!(
        crushed(&mut ind, 0, "straw") > 0,
        "经能量口供电后压碎机应有产出"
    );
}
