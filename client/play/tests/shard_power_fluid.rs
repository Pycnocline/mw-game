//! 烧流体的电力分片：燃气发电机与蒸汽机从机器罐取流体，按游戏时间烧，存档后保持。
#![cfg(feature = "factory")]

mod power_support;

use mw_play::{Industry, VoxelGame};
use power_support::{at, game, row, Mem};

/// 轻质气体的流体编号：化工内容里排第五。
const LIGHT_GAS: u32 = 5;

fn gas_rig(g: &VoxelGame, gas_ml: u32) -> Industry {
    let mut ind = Industry::new(g.registry()).unwrap();
    assert_eq!(ind.fluid_key(LIGHT_GAS), Some("light_gas"));
    let (world, events) = row(
        g,
        &[
            (0, "base:gas_generator_t1"),
            (1, "base:cable_t1"),
            (2, "base:cable_t1"),
            (3, "base:crusher"),
        ],
    );
    ind.apply(&world, &events);
    let filled = ind
        .with_machine(at(0), |m| {
            m.tanks_in[0].write().unwrap().fill(LIGHT_GAS, gas_ml)
        })
        .unwrap();
    assert_eq!(filled.unwrap(), gas_ml);
    ind
}

fn gas_left(ind: &Industry) -> u32 {
    ind.read_machine(at(0), |m| m.tanks_in[0].read().unwrap().amount())
        .unwrap()
}

fn run_gas(ind: &mut Industry, frames: u32, dt: f32) -> u32 {
    let ore = ind.items().id("copper_ore").unwrap().0;
    let dust = ind.items().id("copper_dust").unwrap().0;
    ind.with_machine(at(3), |m| m.input.insert(ore, 4)).unwrap();
    for _ in 0..frames {
        ind.tick(dt);
    }
    ind.with_machine(at(3), |m| m.output.count(dust)).unwrap()
}

#[test]
fn gas_generator_burns_tank_fluid_and_powers_a_machine() {
    let g = game();
    let mut ind = gas_rig(&g, 1000);
    assert!(ind.is_generator(at(0)));
    assert!(run_gas(&mut ind, 200, 0.1) > 0, "烧气供电后压碎机应有产出");
    assert!(gas_left(&ind) < 1000, "罐里的气被烧掉了一部分");
}

#[test]
fn gas_generator_without_gas_gives_no_power() {
    let g = game();
    let mut ind = gas_rig(&g, 1);
    ind.with_machine(at(0), |m| m.tanks_in[0].write().unwrap().drain(1));
    assert_eq!(run_gas(&mut ind, 200, 0.1), 0);
}

#[test]
fn gas_burn_follows_game_time_not_frame_count() {
    let g = game();
    let (mut a, mut b) = (gas_rig(&g, 2000), gas_rig(&g, 2000));
    let (da, db) = (run_gas(&mut a, 600, 0.01), run_gas(&mut b, 1, 6.0));
    assert_eq!(da, db, "同样六秒，成品数一致");
    assert_eq!(gas_left(&a), gas_left(&b), "同样六秒，耗气一致");
}

#[test]
fn gas_tank_and_fuel_survive_a_save_round_trip() {
    let g = game();
    let mut ind = gas_rig(&g, 1000);
    run_gas(&mut ind, 10, 0.1);
    let left = gas_left(&ind);
    let fuel = ind.generator_status(at(0)).unwrap().fuel;
    let mut store = Mem::default();
    assert!(ind.save_state(&mut store).is_empty());
    let mut back = Industry::new(g.registry()).unwrap();
    assert!(back.load_state(&mut store).is_empty());
    let (world, events) = row(
        &g,
        &[
            (0, "base:gas_generator_t1"),
            (1, "base:cable_t1"),
            (2, "base:cable_t1"),
            (3, "base:crusher"),
        ],
    );
    back.apply(&world, &events);
    assert_eq!(gas_left(&back), left);
    assert_eq!(back.generator_status(at(0)).unwrap().fuel, fuel);
}

/// 蒸汽的流体编号：接在化工流体表末尾。
const STEAM: u32 = 16;

#[test]
fn steam_engine_turns_tank_steam_into_power() {
    let g = game();
    let mut ind = Industry::new(g.registry()).unwrap();
    assert_eq!(ind.fluid_key(STEAM), Some("steam"));
    let (world, events) = row(&g, &[(0, "base:steam_engine_t0")]);
    ind.apply(&world, &events);
    assert!(ind.is_generator(at(0)));
    ind.with_machine(at(0), |m| {
        m.tanks_in[0].write().unwrap().fill(STEAM, 1000).unwrap()
    })
    .unwrap();
    for _ in 0..50 {
        ind.tick(0.1);
    }
    let held = ind.generator_status(at(0)).unwrap().fuel;
    assert!(held > 0, "蒸汽已进入发电机的燃料缓冲");
    let left = ind
        .read_machine(at(0), |m| m.tanks_in[0].read().unwrap().amount())
        .unwrap();
    assert!(left < 1000);
}

/// 富集燃料一号与高温等离子的流体编号：接在蒸汽之后。
const ENRICHED_T1: u32 = 17;
const HOT_PLASMA: u32 = 21;

/// 高档电源带同档压碎机：`source` 在 x=0，同档电缆在 x=1、2，压碎机在 x=3。
fn high_tier_run(source: &str, cable: &str, crusher: &str, fluid: u32, ml: u32) -> (u64, u32) {
    let g = game();
    let mut ind = Industry::new(g.registry()).unwrap();
    let (world, events) = row(&g, &[(0, source), (1, cable), (2, cable), (3, crusher)]);
    ind.apply(&world, &events);
    ind.with_machine(at(0), |m| {
        m.tanks_in[0].write().unwrap().fill(fluid, ml).unwrap()
    })
    .unwrap();
    let ore = ind.items().id("copper_ore").unwrap().0;
    let dust = ind.items().id("copper_dust").unwrap().0;
    ind.with_machine(at(3), |m| m.input.insert(ore, 4)).unwrap();
    for _ in 0..200 {
        ind.tick(0.1);
    }
    let made = ind.with_machine(at(3), |m| m.output.count(dust)).unwrap();
    (ind.generator_status(at(0)).unwrap().max_output, made)
}

#[test]
fn enriched_reactor_is_a_stable_tier4_source() {
    let (max, made) = high_tier_run(
        "base:enriched_reactor_controller_t4",
        "base:cable_t4",
        "base:crusher_t4",
        ENRICHED_T1,
        100,
    );
    assert_eq!(max, 2430, "三个四级发电口共 2430");
    assert!(made > 0, "四档压碎机应有产出");
}

#[test]
fn plasma_turbine_is_a_tier5_source() {
    let (max, made) = high_tier_run(
        "base:plasma_turbine_controller_t5",
        "base:cable_t5",
        "base:crusher_t5",
        HOT_PLASMA,
        100,
    );
    assert_eq!(max, 4860);
    assert!(made > 0, "五档压碎机应有产出");
}

#[test]
fn medium_and_large_steam_engines_are_tier1_and_tier2_sources() {
    // 额定输出来自分片表（待平衡）：中型 30、大型 90；同档电缆与压碎机能被带动。
    let (max, made) = high_tier_run(
        "base:steam_engine_t1",
        "base:cable_t1",
        "base:crusher",
        STEAM,
        2000,
    );
    assert_eq!(max, 30);
    assert!(made > 0, "一档压碎机应有产出");
    let (max, made) = high_tier_run(
        "base:steam_engine_t2",
        "base:cable_t2",
        "base:crusher_t2",
        STEAM,
        2000,
    );
    assert_eq!(max, 90);
    assert!(made > 0, "二档压碎机应有产出");
}
