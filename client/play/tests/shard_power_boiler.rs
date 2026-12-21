//! 锅炉与风机：锅炉烧燃料把水变成蒸汽，风机随风出力；都只依赖游戏时间。
#![cfg(feature = "factory")]

mod power_support;

use mw_machine::wind::{wind_permille, WINDOW_MS};
use mw_play::{Industry, VoxelGame};
use power_support::{at, game, row};

/// 水与蒸汽的流体编号（电力分片流体表）。
const WATER: u32 = 1;
const STEAM: u32 = 16;

fn boiler_rig(g: &VoxelGame, fuel: &str, water: u32) -> Industry {
    let mut ind = Industry::new(g.registry()).unwrap();
    let (world, events) = row(g, &[(0, "base:boiler_small_t0")]);
    ind.apply(&world, &events);
    assert_eq!(ind.fluid_key(STEAM), Some("steam"));
    let item = ind.items().id(fuel).unwrap().0;
    ind.with_machine(at(0), |m| {
        m.tanks_in[0].write().unwrap().fill(WATER, water).unwrap();
        m.input.insert(item, 1)
    })
    .unwrap();
    ind
}

fn steam(ind: &Industry) -> u32 {
    ind.read_machine(at(0), |m| m.tanks_out[0].read().unwrap().amount())
        .unwrap()
}

fn run(ind: &mut Industry, frames: u32, dt: f32) {
    for _ in 0..frames {
        ind.tick(dt);
    }
}

#[test]
fn boiler_turns_coal_and_water_into_steam() {
    let g = game();
    let mut ind = boiler_rig(&g, "coal", 2000);
    run(&mut ind, 700, 0.1);
    assert_eq!(steam(&ind), 1200, "一块煤六十秒产 1200 毫升蒸汽");
    let left = ind
        .read_machine(at(0), |m| m.tanks_in[0].read().unwrap().amount())
        .unwrap();
    assert_eq!(left, 800, "耗水等于产汽");
}

#[test]
fn boiler_without_water_makes_no_steam() {
    let g = game();
    let mut ind = boiler_rig(&g, "log", 100);
    run(&mut ind, 300, 0.1);
    assert_eq!(steam(&ind), 0);
}

#[test]
fn boiler_output_follows_game_time_not_frame_count() {
    let g = game();
    let (mut a, mut b) = (boiler_rig(&g, "log", 1000), boiler_rig(&g, "log", 1000));
    run(&mut a, 400, 0.05);
    run(&mut b, 1, 20.0);
    assert_eq!(steam(&a), 360);
    assert_eq!(steam(&a), steam(&b));
}

#[test]
fn wind_is_deterministic_and_varies_by_window() {
    let seen: std::collections::BTreeSet<u64> =
        (0..200).map(|w| wind_permille(w * WINDOW_MS)).collect();
    assert_eq!(seen.len(), 3, "平静、普通、大风三种都出现");
    assert_eq!(
        wind_permille(5 * WINDOW_MS),
        wind_permille(5 * WINDOW_MS + 299_999)
    );
}

fn hub_output(ind: &Industry) -> u64 {
    ind.generator_status(at(0)).unwrap().available
}

#[test]
fn wind_hub_follows_wind_and_needs_open_sky() {
    let g = game();
    let mut ind = Industry::new(g.registry()).unwrap();
    let (world, events) = row(&g, &[(0, "base:wind_hub")]);
    ind.apply(&world, &events);
    let mut outs = std::collections::BTreeSet::new();
    for _ in 0..200 {
        ind.tick(300.0);
        outs.insert(hub_output(&ind));
    }
    assert!(outs.iter().all(|&o| o <= 24));
    assert!(outs.len() > 1, "出力随风变化：{outs:?}");
}

#[test]
fn roofed_wind_hub_gives_nothing() {
    use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};
    let g = game();
    let mut ind = Industry::new(g.registry()).unwrap();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    w.drain_events();
    let hub = g.registry().lookup("base:wind_hub").unwrap();
    let stone = g.registry().lookup("base:stone").unwrap();
    w.set_block(at(0), hub);
    w.set_block(BlockPos::new(0, 3, 1), stone);
    let events = w.drain_events();
    ind.apply(&w, &events);
    for _ in 0..50 {
        ind.tick(300.0);
        assert_eq!(hub_output(&ind), 0, "头顶有顶盖，风进不来");
    }
}
