#![cfg(feature = "factory")]
//! 冶炼结构的炉渣副产、流体入口口的冷却液与入口口过滤（均暂定，待设计）。
//! 手算依据（分片 README 与 balance.rs）：每批耗 3 块矿、出 2 块热锭加 1 块炉渣，工时 4000 毫秒，
//! 每批耗冷却液 10 毫升；升温每秒 100 度到 1000 度需 10 秒，一档炉 1 个工位，批接续：
//! 第 14、18、22 秒完工。出料口每种物品容量 64。
mod smelter_io_kit;
use mw_play::VoxelGame;
use mw_world::{BlockPos, AIR};
use smelter_io_kit::*;
#[allow(dead_code)]
mod common;
use common::{cfg, run};

/// 摆好结构与产线；`feed` 给出冷却液毫升数时接流体入口口；`pipe_out` 为假时拆掉出料口的管，货留在出料口。
fn setup(feed: Option<u32>, pipe_out: bool) -> (VoxelGame, BlockPos) {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 300);
    let o = origin(&g);
    smelter(&mut g, o, true);
    line(&mut g, o);
    if let Some(ml) = feed {
        coolant_feed(&mut g, o, ml);
    }
    if !pipe_out {
        g.set_block(o.offset([5, 0, 0]), AIR).unwrap();
    }
    (g, o)
}

fn run_for(g: &mut VoxelGame, dt: f32, secs: f32) {
    for _ in 0..(secs / dt).round() as u32 {
        IDLE(g, dt);
    }
}

fn out_port(o: BlockPos) -> BlockPos {
    o.offset([4, 0, 0])
}

#[test]
fn each_batch_leaves_two_hot_ingots_and_one_slag_in_the_output_port() {
    // 没有流体入口口（顶上仍是外壳）：不要求冷却液。6 块铁矿 + 3 块铜矿 = 三批：铁 2 批、铜 1 批。
    let (mut g, o) = setup(None, false);
    stock(&mut g, o, &[("iron_ore", 6), ("copper_ore", 3)]);
    IDLE(&mut g, 0.);
    fire(&mut g, o, 3);
    run_for(&mut g, 0.25, 60.);
    let f = g.production_snapshot().furnaces[0].clone();
    assert_eq!((f.delivered, f.loaded, f.queued), (3, 0, 0));
    let out = out_port(o);
    // 热锭 2 x 2 = 4 块铁、1 x 2 = 2 块铜，炉渣 3 x 1 = 3 块。
    assert_eq!(count(&mut g, out, true, "hot_iron_ingot"), 4);
    assert_eq!(count(&mut g, out, true, "hot_copper_ingot"), 2);
    assert_eq!(count(&mut g, out, true, "slag"), 3);
    // 件数守恒：9 块矿 = 6 块热锭 + 3 块炉渣；矿箱、入口口里都已清空。
    assert_eq!(count(&mut g, o.offset([0, 0, -1]), false, "iron_ore"), 0);
    assert_eq!(count(&mut g, o.offset([0, 0, -1]), false, "copper_ore"), 0);
    let chest = g.chest_at(o.offset([0, 0, -3])).unwrap();
    assert_eq!(chest.read().unwrap().total(), 0);
}

#[test]
fn a_full_slag_slot_holds_back_new_batches_like_a_full_hot_ingot_slot() {
    let (mut g, o) = setup(None, false);
    let slag = g.items().id("slag").unwrap().0;
    // 出料口先放 63 块炉渣：只剩 1 格，只够一批的 1 块；第二批要 2 块才不会超容量 64。
    g.industry()
        .unwrap()
        .with_machine(out_port(o), |m| m.output.insert(slag, 63))
        .unwrap();
    stock(&mut g, o, &[("iron_ore", 9)]);
    IDLE(&mut g, 0.);
    fire(&mut g, o, 3);
    run_for(&mut g, 0.25, 90.);
    let f = g.production_snapshot().furnaces[0].clone();
    assert_eq!((f.delivered, f.loaded, f.queued), (1, 0, 2));
    assert_eq!(count(&mut g, out_port(o), true, "slag"), 64);
    assert_eq!(count(&mut g, out_port(o), true, "hot_iron_ingot"), 2);
    // 另 6 块矿原样留在入口口，没有丢。
    assert_eq!(count(&mut g, o.offset([0, 0, -1]), false, "iron_ore"), 6);
}

#[test]
fn without_coolant_the_furnace_releases_no_new_batch_and_shows_waiting_fluid() {
    // 罐里只有 25 毫升：每批 10 毫升，放行两批后剩 5 毫升，第三批放不出。
    let (mut g, o) = setup(Some(25), false);
    stock(&mut g, o, &[("iron_ore", 6), ("copper_ore", 3)]);
    IDLE(&mut g, 0.);
    fire(&mut g, o, 3);
    run_for(&mut g, 0.25, 60.);
    let f = g.production_snapshot().furnaces[0].clone();
    assert_eq!((f.delivered, f.loaded, f.queued), (2, 0, 1));
    assert_eq!(f.blocked.as_deref(), Some("WaitingFluid"));
    assert_eq!(port_coolant(&mut g, o), 5);
    // 铁矿两批用完，铜矿 3 块没动；已出 4 块热铁锭与 2 块炉渣。
    assert_eq!(count(&mut g, o.offset([0, 0, -1]), false, "copper_ore"), 3);
    assert_eq!(count(&mut g, out_port(o), true, "hot_iron_ingot"), 4);
    assert_eq!(count(&mut g, out_port(o), true, "slag"), 2);
    // 再灌 10 毫升：5 + 10 = 15，放行第三批后剩 5 毫升，铜矿变成 2 块热铜锭与 1 块炉渣。
    add_coolant(&mut g, o, 10);
    run_for(&mut g, 0.25, 40.);
    let f = g.production_snapshot().furnaces[0].clone();
    assert_eq!((f.delivered, f.loaded, f.queued), (3, 0, 0));
    assert_eq!(port_coolant(&mut g, o), 5);
    assert_eq!(count(&mut g, out_port(o), true, "hot_copper_ingot"), 2);
    assert_eq!(count(&mut g, out_port(o), true, "slag"), 3);
}

/// 整条线（冷却液入流体口、矿入入口口、热锭经管进冷却器）90 秒游戏时间，每帧 `dt` 秒。
fn line_state(dt: f32) -> [u32; 8] {
    let (mut g, o) = setup(Some(100), true);
    stock(&mut g, o, &[("iron_ore", 6), ("copper_ore", 3)]);
    IDLE(&mut g, 0.);
    fire(&mut g, o, 3);
    run_for(&mut g, dt, 90.);
    let (out, cooler) = (out_port(o), o.offset([7, 0, 0]));
    let transit = g.industry().unwrap().pipes().in_transit();
    [
        g.production_snapshot().furnaces[0].delivered as u32,
        count(&mut g, out, true, "hot_iron_ingot") + count(&mut g, out, true, "hot_copper_ingot"),
        count(&mut g, out, true, "slag"),
        count(&mut g, cooler, true, "iron_ingot"),
        count(&mut g, cooler, true, "copper_ingot"),
        count(&mut g, cooler, false, "slag"),
        port_coolant(&mut g, o),
        transit,
    ]
}

#[test]
fn ore_and_coolant_in_by_pipe_hot_ingots_and_slag_out_and_the_cooler_makes_ingots() {
    let r = line_state(0.25);
    // 三批交付；铁锭 2 x 2 = 4、铜锭 1 x 2 = 2；出料口已被管清空，管内无货。
    assert_eq!((r[0], r[1], r[2], r[3], r[4], r[7]), (3, 0, 0, 4, 2, 0));
    // 炉渣共用同一条管，被送进冷却器的入料库存：3 批 x 1 = 3 块（没有标签过滤，待设计）。
    assert_eq!(r[5], 3);
    // 灌入 100 毫升，三批各 10 毫升：入口口罐里剩 70。
    assert_eq!(r[6], 70);
}

#[test]
fn different_frame_lengths_give_the_same_slag_and_coolant_accounts() {
    assert_eq!(line_state(0.1), line_state(0.5));
}

#[test]
fn slag_and_the_remaining_batch_survive_a_save_and_finish_after_reopening() {
    let path = std::env::temp_dir().join(format!("mw-smelter-slag-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let mut g = VoxelGame::open(Some(path.clone()), 7, cfg()).unwrap();
    run(&mut g, 300);
    let o = origin(&g);
    smelter(&mut g, o, true);
    line(&mut g, o);
    coolant_feed(&mut g, o, 100);
    stock(&mut g, o, &[("iron_ore", 3)]);
    IDLE(&mut g, 0.);
    fire(&mut g, o, 1);
    // 12 秒：10 秒升温，批已开工并扣了 10 毫升冷却液，还没交付。
    run_for(&mut g, 0.25, 12.);
    assert_eq!(g.production_snapshot().furnaces[0].loaded, 1);
    assert_eq!(port_coolant(&mut g, o), 90);
    g.save().unwrap();
    drop(g);
    let mut g = VoxelGame::open(Some(path.clone()), 7, cfg()).unwrap();
    for _ in 0..2000 {
        IDLE(&mut g, 0.);
        let ends = [[0, 0, 3], [4, 0, 0], [0, 1, 0], [0, 3, 0], [7, 0, 0]];
        if ends.iter().all(|d| g.block(o.offset(*d)).is_some()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    IDLE(&mut g, 0.);
    // 读回后冷却液不再被扣第二次，在制批仍是 1 批。
    assert_eq!(port_coolant(&mut g, o), 90);
    let _ = g
        .industry()
        .unwrap()
        .add_fuel(o.offset([0, 0, 3]), "coal", 64);
    run_for(&mut g, 0.25, 20.);
    let f = g.production_snapshot().furnaces[0].clone();
    assert_eq!((f.delivered, f.loaded, f.queued), (1, 0, 0));
    // 热铁锭 2 块（冷却器 5 秒一块，20 秒内已冷却成 2 块铁锭）、炉渣 1 块（随管进了冷却器入库存），管内无货。
    let (out, cooler) = (out_port(o), o.offset([7, 0, 0]));
    let transit = g.industry().unwrap().pipes().in_transit();
    let hot = count(&mut g, out, true, "hot_iron_ingot")
        + count(&mut g, cooler, false, "hot_iron_ingot")
        + count(&mut g, cooler, true, "iron_ingot");
    let slag = count(&mut g, out, true, "slag") + count(&mut g, cooler, false, "slag");
    assert_eq!((hot, slag, transit), (2, 1, 0));
    assert_eq!(port_coolant(&mut g, o), 90);
    let _ = std::fs::remove_dir_all(&path);
}
