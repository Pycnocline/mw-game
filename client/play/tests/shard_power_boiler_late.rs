//! 锅炉后期端到端测试：取水机限水面、日照蒸馏器限白天、泄压阀信号控制与小锅炉停烧降温。
#![cfg(feature = "factory")]

mod power_support;

use mw_machine::{DAYLIGHT_MS, DAY_MS};
use mw_play::Industry;
use mw_world::{BlockRegistry, Chunk, ChunkPos, World, AIR};
use power_support::{at, game, row};

const STEAM: u32 = 16;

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

#[test]
fn water_pump_t0_requires_adjacent_water_surface() {
    let g = game();
    let mut ind = Industry::new(g.registry()).unwrap();
    let mut w = World::new();
    w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    w.drain_events();
    let pump = g.registry().lookup("base:water_pump_t0").unwrap();
    let water = g.registry().lookup("base:water").unwrap();
    let pos = at(0);
    w.set_block(pos, pump);
    let ev = w.drain_events();
    ind.apply(&w, &ev);

    // 没有相邻水面：不抽水。
    for _ in 0..100 {
        ind.tick(0.1);
    }
    assert_eq!(tank_amount(&ind, true), 0);

    // 在旁边放一格水面：开始按 500 mL / 2s 抽水。
    w.set_block(pos.offset([1, 0, 0]), water);
    let ev = w.drain_events();
    ind.apply(&w, &ev);
    for _ in 0..40 {
        ind.tick(0.1);
    }
    assert_eq!(tank_amount(&ind, true), 1000);

    // 移除水面：立即停止。
    w.set_block(pos.offset([1, 0, 0]), AIR);
    let ev = w.drain_events();
    ind.apply(&w, &ev);
    for _ in 0..40 {
        ind.tick(0.1);
    }
    assert_eq!(tank_amount(&ind, true), 1000);
}

#[test]
fn solar_still_t0_works_only_during_daytime() {
    let g = game();
    let mut ind = Industry::new(g.registry()).unwrap();
    let (world, events) = row(&g, &[(0, "base:solar_still_t0")]);
    ind.apply(&world, &events);
    let distilled = fluid_id(&ind, "distilled_water");

    // 白天 0..30s 产 300 mL。
    for _ in 0..300 {
        ind.tick(0.1);
    }
    assert_eq!(tank_amount(&ind, true), 300);

    // 推进到黑夜 720s 处（输出罐上限 2000 mL，白天 720s 已装满）。
    ind.advance_shop(DAYLIGHT_MS - ind.now_ms()).unwrap();
    assert_eq!(tank_amount(&ind, true), 2000);

    // 清空输出罐，整个黑夜不产一滴水。
    ind.with_machine(at(0), |m| {
        m.tanks_out[0].write().unwrap().drain(2000);
    })
    .unwrap();
    ind.advance_shop(DAY_MS - ind.now_ms()).unwrap();
    assert_eq!(tank_amount(&ind, true), 0);

    // 第二天黎明后 20s 恢复产出 200 mL。
    ind.advance_shop(20_000).unwrap();
    assert_eq!(tank_amount(&ind, true), 200);
    let kind = ind
        .read_machine(at(0), |m| {
            m.tanks_out[0].read().unwrap().contents().map(|c| c.0)
        })
        .unwrap();
    assert_eq!(kind, Some(distilled));
}

#[test]
fn relief_valve_signal_controls_venting() {
    let g = game();
    let mut ind = Industry::new(g.registry()).unwrap();
    let (world, events) = row(&g, &[(0, "base:steam_relief_valve_t0")]);
    ind.apply(&world, &events);
    ind.with_machine(at(0), |m| {
        m.tanks_in[0].write().unwrap().fill(STEAM, 3000).unwrap();
    })
    .unwrap();
    let id = ind.shop.factory.machines.machine_at(at(0)).unwrap();
    let probe = ind.shop.factory.machine_probe(id).unwrap();

    probe.set_signal_open(Some(false));
    for _ in 0..40 {
        ind.tick(0.1);
    }
    assert_eq!(tank_amount(&ind, false), 3000);

    probe.set_signal_open(Some(true));
    for _ in 0..30 {
        ind.tick(0.1);
    }
    // 0..2s 完成第一批，2..3s 正在做第二批并预扣 1000 mL，罐内余 1000 mL。
    assert_eq!(tank_amount(&ind, false), 1000);

    probe.set_signal_open(None);
    for _ in 0..40 {
        ind.tick(0.1);
    }
    assert_eq!(tank_amount(&ind, false), 1000);
}

#[test]
fn small_boiler_cools_down_after_fuel_stops() {
    let g = game();
    let mut ind = Industry::new(g.registry()).unwrap();
    let (world, events) = row(&g, &[(0, "base:boiler_small_t0")]);
    ind.apply(&world, &events);
    let water = fluid_id(&ind, "water");
    let log = ind.items().id("log").unwrap().0;
    ind.with_machine(at(0), |m| {
        m.tanks_in[0].write().unwrap().fill(water, 1000).unwrap();
        m.input.insert(log, 1);
    })
    .unwrap();

    // 100s 升温 + 18s 烧完。
    ind.advance_shop(118_000).unwrap();
    assert_eq!(tank_amount(&ind, true), 360);
    assert_eq!(ind.read_machine(at(0), |m| m.warm_ms()).unwrap(), 100_000);

    // 停烧 200s 后凉透回冷态。
    ind.advance_shop(200_000).unwrap();
    assert_eq!(ind.read_machine(at(0), |m| m.warm_ms()).unwrap(), 0);
}
