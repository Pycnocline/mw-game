#![cfg(feature = "factory")]
//! 冶炼结构的物料口（暂定）：矿经物品管进入入口口，批完成时热锭放进出料口，再经物品管进冷却器出锭。
//! 手算依据（分片 README 与 balance.rs）：每批耗 3 块矿、出 2 块热锭，工时 4000 毫秒，
//! 升温每秒 100 度到 1000 度需 10 秒；冷却器每块热锭 5000 毫秒、冷却液 30 毫升。
mod smelter_io_kit;
use mw_play::VoxelGame;
use smelter_io_kit::*;
#[allow(dead_code)]
mod common;
use common::{cfg, run};

/// 总共 `secs` 秒游戏时间，每帧 `dt` 秒；返回终态摘要。
fn scenario(dt: f32, secs: f32) -> [u32; 9] {
    run_line(VoxelGame::new(7, cfg()).unwrap(), dt, secs, false)
}

fn run_line(mut g: VoxelGame, dt: f32, secs: f32, split: bool) -> [u32; 9] {
    run(&mut g, 300);
    let o = origin(&g);
    smelter(&mut g, o, true);
    if split {
        // 先登记物料口，再隔开一整页设备，让冷却器落在下一页。
        IDLE(&mut g, 0.);
        for x in -8..8 {
            for z in -8..8 {
                place(&mut g, o.offset([x, 3, z]), "crusher");
            }
        }
        IDLE(&mut g, 0.);
        assert!(g.production_snapshot().machines > 256);
    }
    line(&mut g, o);
    // 6 块铁矿加 3 块铜矿：三批。
    stock(&mut g, o, &[("iron_ore", 6), ("copper_ore", 3)]);
    IDLE(&mut g, 0.);
    assert_eq!(g.production_snapshot().structures.formed, 1);
    fire(&mut g, o, 3);
    for _ in 0..(secs / dt).round() as u32 {
        IDLE(&mut g, dt);
    }
    let furnace = g.production_snapshot().furnaces[0].clone();
    let chest = g
        .chest_at(o.offset([0, 0, -3]))
        .unwrap()
        .read()
        .unwrap()
        .total();
    let (in_port, out_port) = (o.offset([0, 0, -1]), o.offset([4, 0, 0]));
    let cooler = o.offset([7, 0, 0]);
    let ml = g
        .tank_at(o.offset([9, 0, 0]))
        .unwrap()
        .read()
        .unwrap()
        .amount();
    [
        chest,
        count(&mut g, in_port, false, "iron_ore") + count(&mut g, in_port, false, "copper_ore"),
        furnace.delivered as u32,
        count(&mut g, out_port, true, "hot_iron_ingot")
            + count(&mut g, out_port, true, "hot_copper_ingot"),
        count(&mut g, cooler, true, "iron_ingot"),
        count(&mut g, cooler, true, "copper_ingot"),
        furnace.loaded as u32 + furnace.queued as u32,
        ml,
        g.industry().unwrap().pipes().in_transit(),
    ]
}

#[test]
fn ore_goes_in_by_pipe_hot_ingots_go_out_by_pipe_and_the_cooler_makes_ingots() {
    // 时间线：约 10 秒升温（矿经管到口的时间在升温内），三批各 4 秒接续：第 14、18、22 秒完工；
    // 热锭 4 块铁、2 块铜；冷却器逐块 5 秒、共 6 块 30 秒，最后一块约第 22 + 管程 + 30 秒前后完成。给 90 秒。
    let r = scenario(0.25, 90.);
    // 矿箱空、入口口空、炉内无在制、出料口无积压、管内无货。
    assert_eq!((r[0], r[1], r[3], r[6], r[8]), (0, 0, 0, 0, 0));
    // 三批交付；铁锭 2 批 x 2 = 4，铜锭 1 批 x 2 = 2；数量守恒：9 块矿 = 3 批 x 3。
    assert_eq!((r[2], r[4], r[5]), (3, 4, 2));
    // 冷却液 6 块 x 30 毫升 = 180 毫升，罐里剩 1000 - 180 - 冷却器内余量（冷却液只在开始一块时扣，罐已被抽走后留在冷却器入罐）。
    assert!(r[7] < 1000);
}

#[test]
fn smelter_and_cooler_on_different_pages_keep_the_same_accounts() {
    let run_pages = |sim| {
        let budget = mw_runtime::ThreadBudget {
            sim,
            chunks: 2,
            reserved: 1,
        };
        let g = VoxelGame::open_profile_with_budget(
            &Default::default(),
            None,
            7,
            cfg(),
            Default::default(),
            budget,
        )
        .unwrap();
        assert_eq!(g.industry_threads(), sim);
        run_line(g, 0.25, 90., true)
    };
    let serial = run_pages(1);
    assert_eq!((serial[2], serial[4], serial[5]), (3, 4, 2));
    assert_eq!(run_pages(4), serial);
}

#[test]
fn different_frame_lengths_give_the_same_industrial_state() {
    // 同样 90 秒游戏时间，每帧 0.1 秒与每帧 0.5 秒，终态逐项相同。
    assert_eq!(scenario(0.1, 90.), scenario(0.5, 90.));
}

#[test]
fn an_ore_without_a_hot_ingot_mapping_stays_in_the_port_and_no_batch_starts() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 300);
    let o = origin(&g);
    smelter(&mut g, o, true);
    line(&mut g, o);
    stock(&mut g, o, &[("coal", 3)]);
    IDLE(&mut g, 0.);
    fire(&mut g, o, 1);
    for _ in 0..80 {
        IDLE(&mut g, 0.25);
    }
    let f = g.production_snapshot().furnaces[0].clone();
    assert_eq!((f.delivered, f.running, f.loaded, f.queued), (0, 0, 0, 1));
    assert_eq!(f.blocked.as_deref(), Some("WaitingItems"));
    // 入口口只放行映射矿：煤被口拒收，口里一块没有。被拒的煤留在管的末段（管的规则：下游不收就留在末段），
    // 箱子加管内在途合计仍是 3 块，一块没丢；管被它堵住的问题见分片 README“待设计”。
    assert_eq!(count(&mut g, o.offset([0, 0, -1]), false, "coal"), 0);
    let chest = g.chest_at(o.offset([0, 0, -3])).unwrap();
    let total = chest.read().unwrap().total() + g.industry().unwrap().pipes().in_transit();
    assert_eq!(total, 3);
}

#[test]
fn a_full_output_port_holds_back_new_batches_instead_of_losing_ingots() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 300);
    let o = origin(&g);
    smelter(&mut g, o, true);
    line(&mut g, o);
    // 出料口不接管：热铁锭容量 64，满 64 块后再放行会超出，所以停在 64。
    let (out, hot) = (
        o.offset([4, 0, 0]),
        g.items().id("hot_iron_ingot").unwrap().0,
    );
    g.industry()
        .unwrap()
        .with_machine(out, |m| m.output.insert(hot, 62))
        .unwrap();
    g.set_block(o.offset([5, 0, 0]), mw_world::AIR).unwrap();
    stock(&mut g, o, &[("iron_ore", 9)]);
    IDLE(&mut g, 0.);
    fire(&mut g, o, 3);
    for _ in 0..200 {
        IDLE(&mut g, 0.25);
    }
    // 62 + 2 = 64：只放行一批；其余 6 块矿仍在入口口，批数 2 仍待交。
    let f = g.production_snapshot().furnaces[0].clone();
    assert_eq!((f.delivered, f.loaded, f.queued), (1, 0, 2));
    assert_eq!(count(&mut g, out, true, "hot_iron_ingot"), 64);
    assert_eq!(count(&mut g, o.offset([0, 0, -1]), false, "iron_ore"), 6);
}
