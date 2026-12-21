#![cfg(feature = "factory")]
//! 冶炼结构的耗材口（耐火砖）、炉衬格（炉衬限制目标炉温）与排放口（烟尘）。均暂定，待设计。
//! 手算依据（分片 README 与 balance.rs）：一档炉升温每秒 100 度，到 1000 度需 10 秒；一批工时 4000 毫秒，
//! 3 批接续；第 1、21、41…批开工时扣一块耐火砖，所以 3 批只扣 1 块；每批出 1 件烟尘；排放口每种物品容量 64；
//! 耗材口的耐火砖按“炉里备 1 块”补进炉。
mod smelter_io_kit;
use mw_play::VoxelGame;
use mw_world::BlockPos;
use smelter_io_kit::*;
#[allow(dead_code)]
mod common;
use common::{cfg, run};

fn supply_at(o: BlockPos) -> BlockPos {
    o.offset([-1, 0, 0])
}

fn exhaust_at(o: BlockPos) -> BlockPos {
    o.offset([-1, 1, 0])
}

/// 摆好结构与产线，再按需摆耗材口与排放口。
fn setup(supply: bool, exhaust: bool) -> (VoxelGame, BlockPos) {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 300);
    let o = origin(&g);
    smelter(&mut g, o, true);
    line(&mut g, o);
    if supply {
        place(&mut g, supply_at(o), "port_supply");
    }
    if exhaust {
        place(&mut g, exhaust_at(o), "port_exhaust");
    }
    g.frame(&Default::default(), 0.);
    (g, o)
}

fn run_for(g: &mut VoxelGame, dt: f32, secs: f32) {
    for _ in 0..(secs / dt).round() as u32 {
        IDLE(g, dt);
    }
}

/// 下订单（不送砖）：返回命令是否被接受。每条命令用新的操作号，免得被当成重放。
fn order(g: &mut VoxelGame, o: BlockPos, batches: u32, deg: u32) -> bool {
    static OP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(100);
    let op = OP.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let cmd = command(g, op, o, "furnace_order", &format!("{batches} {deg}"));
    g.production_command(cmd).is_ok()
}

/// 往口机器的入料库存里放物品，返回放进去的件数。
fn put(g: &mut VoxelGame, p: BlockPos, key: &str, n: u32) -> u32 {
    let id = g.items().id(key).unwrap().0;
    g.industry()
        .unwrap()
        .with_machine(p, |m| m.input.insert(id, n))
        .unwrap()
}

fn take(g: &mut VoxelGame, p: BlockPos, key: &str, n: u32) -> u32 {
    let id = g.items().id(key).unwrap().0;
    g.industry()
        .unwrap()
        .with_machine(p, |m| m.input.extract(id, n))
        .unwrap()
}

#[test]
fn bricks_come_from_the_supply_port_and_every_brick_stays_in_one_place() {
    let (mut g, o) = setup(true, false);
    // 耗材口只收耐火砖（容量 64）和炉衬，别的物品被拒收。
    assert_eq!(put(&mut g, supply_at(o), "refractory_brick", 2), 2);
    assert_eq!(put(&mut g, supply_at(o), "iron_ore", 5), 0);
    stock(&mut g, o, &[("iron_ore", 9)]);
    IDLE(&mut g, 0.);
    assert!(order(&mut g, o, 3, 1000));
    run_for(&mut g, 0.25, 60.);
    let f = g.production_snapshot().furnaces[0].clone();
    assert_eq!((f.delivered, f.loaded, f.queued), (3, 0, 0));
    // 3 批只在第 1 批开工时扣 1 块砖；2 块砖 = 已扣 1 + 炉里备着 1 + 耗材口剩 0。
    let in_port = count(&mut g, supply_at(o), false, "refractory_brick");
    assert_eq!((f.bricks, in_port), (1, 0));
}

#[test]
fn without_bricks_the_batch_waits_and_shows_missing_bricks_until_one_arrives() {
    let (mut g, o) = setup(true, false);
    stock(&mut g, o, &[("iron_ore", 3)]);
    IDLE(&mut g, 0.);
    assert!(order(&mut g, o, 1, 1000));
    run_for(&mut g, 0.25, 30.);
    let f = g.production_snapshot().furnaces[0].clone();
    // 矿已取走、批已交给炉子，但没有砖开不了工。
    assert_eq!((f.delivered, f.loaded), (0, 1));
    assert_eq!(f.blocked.as_deref(), Some("MissingBricks"));
    put(&mut g, supply_at(o), "refractory_brick", 1);
    run_for(&mut g, 0.25, 20.);
    let f = g.production_snapshot().furnaces[0].clone();
    assert_eq!((f.delivered, f.loaded), (1, 0));
    assert_eq!(f.blocked.as_deref(), Some("NoOrder"));
}

#[test]
fn each_batch_puts_one_soot_in_the_exhaust_port_and_a_full_port_holds_new_batches_back() {
    let (mut g, o) = setup(false, true);
    stock(&mut g, o, &[("iron_ore", 9)]);
    IDLE(&mut g, 0.);
    fire(&mut g, o, 3);
    run_for(&mut g, 0.25, 60.);
    assert_eq!(count(&mut g, exhaust_at(o), true, "soot"), 3);
    assert_eq!(g.production_snapshot().furnaces[0].delivered, 3);
    // 清空后只给排放口留 1 格：第一批放行（占 1），第二批要 2 格才放得下，被挡住。
    let soot = g.items().id("soot").unwrap().0;
    g.industry()
        .unwrap()
        .with_machine(exhaust_at(o), |m| {
            m.output.extract(soot, 3);
            m.output.insert(soot, 63)
        })
        .unwrap();
    stock(&mut g, o, &[("iron_ore", 9)]);
    IDLE(&mut g, 0.);
    assert!(order(&mut g, o, 3, 1000));
    run_for(&mut g, 0.25, 90.);
    let f = g.production_snapshot().furnaces[0].clone();
    assert_eq!((f.delivered, f.loaded, f.queued), (4, 0, 2));
    assert_eq!(f.blocked.as_deref(), Some("ExhaustFull"));
    assert_eq!(count(&mut g, exhaust_at(o), true, "soot"), 64);
    // 另 6 块矿原样留在入口口，没有丢；取走烟尘后继续。
    assert_eq!(count(&mut g, o.offset([0, 0, -1]), false, "iron_ore"), 6);
    g.industry()
        .unwrap()
        .with_machine(exhaust_at(o), |m| m.output.extract(soot, 64))
        .unwrap();
    run_for(&mut g, 0.25, 60.);
    let f = g.production_snapshot().furnaces[0].clone();
    assert_eq!((f.delivered, f.queued), (6, 0));
    assert_eq!(count(&mut g, exhaust_at(o), true, "soot"), 2);
}

#[test]
fn a_furnace_without_an_exhaust_port_makes_no_soot() {
    let (mut g, o) = setup(false, false);
    stock(&mut g, o, &[("iron_ore", 3)]);
    IDLE(&mut g, 0.);
    fire(&mut g, o, 1);
    run_for(&mut g, 0.25, 40.);
    assert_eq!(g.production_snapshot().furnaces[0].delivered, 1);
    let soot = g.items().id("soot").unwrap().0;
    let total = g
        .industry()
        .unwrap()
        .with_machine(o.offset([4, 0, 0]), |m| m.output.count(soot))
        .unwrap();
    assert_eq!(total, 0);
}

#[test]
fn the_liner_slot_caps_the_target_temperature_by_the_best_liner_installed() {
    let (mut g, o) = setup(true, false);
    // 没装炉衬不设上限：5000 度的订单可以下。
    assert!(order(&mut g, o, 1, 5000));
    // 一档炉衬最高 2000 度、三档 4500 度（分片 industry-structures-2）：目标不得超过最高一档。
    assert_eq!(put(&mut g, supply_at(o), "liner_t1", 1), 1);
    // 炉衬格每种只一格，装上不消耗。
    assert_eq!(put(&mut g, supply_at(o), "liner_t1", 1), 0);
    assert!(!order(&mut g, o, 1, 2500));
    assert!(order(&mut g, o, 1, 2000));
    assert_eq!(put(&mut g, supply_at(o), "liner_t3", 1), 1);
    assert!(!order(&mut g, o, 1, 4600));
    assert!(order(&mut g, o, 1, 4500));
    // 低于配方温度（1000 度）的订单照旧拒绝。
    assert!(!order(&mut g, o, 1, 900));
}

#[test]
fn replacing_the_liner_with_a_weaker_one_clamps_the_running_target() {
    let (mut g, o) = setup(true, false);
    put(&mut g, supply_at(o), "refractory_brick", 1);
    put(&mut g, supply_at(o), "liner_t3", 1);
    stock(&mut g, o, &[("iron_ore", 3)]);
    IDLE(&mut g, 0.);
    assert!(order(&mut g, o, 1, 3000));
    // 订单下好后、放行前换成一档炉衬：炉子只升到 2000 度。
    assert_eq!(take(&mut g, supply_at(o), "liner_t3", 1), 1);
    put(&mut g, supply_at(o), "liner_t1", 1);
    let mut hottest = 0;
    for _ in 0..240 {
        IDLE(&mut g, 0.25);
        hottest = hottest.max(g.production_snapshot().furnaces[0].temp_deg);
    }
    assert_eq!(g.production_snapshot().furnaces[0].delivered, 1);
    assert!(hottest <= 2000, "最高炉温 {hottest}");
}

/// 耗材口与排放口都接着的整条线 90 秒：每帧 `dt` 秒，返回账目。
fn ledger(dt: f32) -> [u32; 5] {
    let (mut g, o) = setup(true, true);
    put(&mut g, supply_at(o), "refractory_brick", 3);
    stock(&mut g, o, &[("iron_ore", 6), ("copper_ore", 3)]);
    IDLE(&mut g, 0.);
    assert!(order(&mut g, o, 3, 1000));
    run_for(&mut g, dt, 90.);
    let f = g.production_snapshot().furnaces[0].clone();
    [
        f.delivered as u32,
        f.bricks,
        count(&mut g, supply_at(o), false, "refractory_brick"),
        count(&mut g, exhaust_at(o), true, "soot"),
        count(&mut g, o.offset([4, 0, 0]), true, "slag"),
    ]
}

#[test]
fn different_frame_lengths_give_the_same_brick_and_soot_accounts() {
    let a = ledger(0.1);
    assert_eq!(a, ledger(0.5));
    // 3 批、3 件烟尘；3 块砖 = 已扣 1 + 炉里 1 + 耗材口 1。
    assert_eq!((a[0], a[3]), (3, 3));
    assert_eq!(1 + a[1] + a[2], 3);
}
