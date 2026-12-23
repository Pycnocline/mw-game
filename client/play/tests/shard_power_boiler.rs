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
    run(&mut ind, 1700, 0.1);
    assert_eq!(
        steam(&ind),
        1200,
        "冷态先升温一百秒，再烧六十秒，产 1200 毫升蒸汽"
    );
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
    run(&mut a, 2400, 0.05);
    run(&mut b, 1, 120.0);
    assert_eq!(
        steam(&a),
        360,
        "冷态一百秒加烧木十八秒，一百二十秒内刚好出完"
    );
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
    use mw_world::{BlockRegistry, Chunk, ChunkPos, World, AIR};
    let g = game();
    let mut ind = Industry::new(g.registry()).unwrap();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    w.drain_events();
    let hub = g.registry().lookup("base:wind_hub").unwrap();
    let stone = g.registry().lookup("base:stone").unwrap();
    w.set_block(at(0), hub);
    // 风机自己占到主格上面第四格，再往上才算顶盖。
    let hub_at = at(0);
    w.set_block(hub_at.offset([0, 5, 0]), stone);
    let events = w.drain_events();
    ind.apply(&w, &events);
    for _ in 0..50 {
        ind.tick(300.0);
        assert_eq!(hub_output(&ind), 0, "头顶有顶盖，风进不来");
    }
}

/// 按键名找游戏里的流体编号（编号随流体表增长，不写死）。
fn fluid_id(ind: &Industry, key: &str) -> u32 {
    (0..400).find(|&i| ind.fluid_key(i) == Some(key)).unwrap()
}

fn tank_amount(ind: &Industry, out: bool) -> u32 {
    ind.read_machine(at(0), |m| {
        let t = if out { &m.tanks_out[0] } else { &m.tanks_in[0] };
        t.read().unwrap().amount()
    })
    .unwrap()
}

fn rig(block: &str, fill: &[(usize, u32, u32)]) -> Industry {
    let g = game();
    let mut ind = Industry::new(g.registry()).unwrap();
    let (world, events) = row(&g, &[(0, block)]);
    ind.apply(&world, &events);
    ind.with_machine(at(0), |m| {
        for &(tank, fluid, ml) in fill {
            m.tanks_in[tank].write().unwrap().fill(fluid, ml).unwrap();
        }
    })
    .unwrap();
    ind
}

#[test]
fn steam_tank_passes_steam_through_a_buffer() {
    let mut ind = rig("base:steam_tank_t0", &[(0, STEAM, 1000)]);
    run(&mut ind, 200, 0.1);
    assert_eq!(
        tank_amount(&ind, true),
        1000,
        "十秒内一千毫升蒸汽全部进了输出罐"
    );
    assert_eq!(tank_amount(&ind, false), 0);
}

#[test]
fn liquid_boiler_burns_fuel_oil_for_steam() {
    let oil_id = fluid_id(&rig("base:steam_tank_t0", &[]), "fuel_oil");
    let mut ind = rig(
        "base:boiler_firebox_liquid_t2",
        &[(0, WATER, 2400), (1, oil_id, 80)],
    );
    run(&mut ind, 450, 0.1);
    assert_eq!(
        tank_amount(&ind, true),
        2400,
        "两批各 1200 毫升蒸汽，每批二十秒"
    );
    let oil = ind
        .read_machine(at(0), |m| m.tanks_in[1].read().unwrap().amount())
        .unwrap();
    assert_eq!(oil, 0, "每批耗燃油 40 毫升");
}

#[test]
fn relief_valve_vents_steam_without_output() {
    let mut ind = rig("base:steam_relief_valve_t0", &[(0, STEAM, 3000)]);
    // 默认关闭：十秒不放汽。
    run(&mut ind, 100, 0.1);
    assert_eq!(tank_amount(&ind, false), 3000, "默认关闭时不放汽");
    // 手动打开：十秒放空三千毫升。
    assert_eq!(ind.shop.factory.set_valve_open(at(0), true), Some(true));
    run(&mut ind, 100, 0.1);
    assert_eq!(tank_amount(&ind, false), 0, "打开后十秒放空三千毫升");
}

#[test]
fn solar_still_makes_distilled_water_slowly() {
    let mut ind = rig("base:solar_still_t0", &[]);
    let distilled = fluid_id(&ind, "distilled_water");
    run(&mut ind, 300, 0.1);
    assert_eq!(
        tank_amount(&ind, true),
        300,
        "每十秒一百毫升，三十秒三百毫升"
    );
    let kind = ind
        .read_machine(at(0), |m| {
            m.tanks_out[0].read().unwrap().contents().map(|c| c.0)
        })
        .unwrap();
    assert_eq!(kind, Some(distilled));
}

#[test]
fn small_boiler_warms_up_once_and_results_ignore_frame_rate() {
    let g = game();
    let (mut a, mut b) = (boiler_rig(&g, "log", 1000), boiler_rig(&g, "log", 1000));
    // 冷态：升温一百秒加烧木十八秒，一百一十八秒之前一滴汽也没有。
    run(&mut a, 1170, 0.1);
    run(&mut b, 1, 117.0);
    assert_eq!((steam(&a), steam(&b)), (0, 0), "升温未完不出汽");
    run(&mut a, 20, 0.1);
    run(&mut b, 1, 2.0);
    assert_eq!((steam(&a), steam(&b)), (360, 360), "不同帧率同一时刻出汽");
    // 热态：再放一根木头，只需烧十八秒。
    for ind in [&mut a, &mut b] {
        let log = ind.items().id("log").unwrap().0;
        ind.with_machine(at(0), |m| m.input.insert(log, 1)).unwrap();
    }
    run(&mut a, 190, 0.1);
    run(&mut b, 1, 19.0);
    assert_eq!((steam(&a), steam(&b)), (720, 720), "热态不再升温");
}

#[test]
fn small_boiler_warm_state_survives_a_save_round_trip() {
    use power_support::Mem;
    let g = game();
    let mut ind = boiler_rig(&g, "log", 1000);
    run(&mut ind, 1200, 0.1);
    assert_eq!(steam(&ind), 360);
    let mut store = Mem::default();
    assert!(ind.save_state(&mut store).is_empty());
    let mut back = Industry::new(g.registry()).unwrap();
    assert!(back.load_state(&mut store).is_empty());
    let (world, events) = row(&g, &[(0, "base:boiler_small_t0")]);
    back.apply(&world, &events);
    let log = back.items().id("log").unwrap().0;
    back.with_machine(at(0), |m| m.input.insert(log, 1))
        .unwrap();
    run(&mut back, 190, 0.1);
    assert_eq!(steam(&back), 720, "读档后仍是热态，只烧十八秒");
}
