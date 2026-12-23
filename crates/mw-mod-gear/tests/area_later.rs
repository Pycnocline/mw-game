//! 区域建造器后期组经 `GearSystem` 走通，世界、背包与能量由内存宿主提供。期望值按规则常量手算：
//! 一型每边上限 16、每秒 20 块、单块耗能 10；增速件速率翻倍；节能件耗能减半；
//! 只有真正改动的格才耗料耗能，无需改动的格只占时间；撤销只留 5 条并复核方块仍是改动后的样子；
//! 虚线停留 60000 毫秒。区域按 x、y、z 顺序处理。

mod support;

use mw_mod_gear::host::{AreaHost, AreaOp, AreaReport, AreaRun, AreaStop};
use mw_mod_gear::GearSystem;
use mw_runtime::Coord;
use mw_runtime::System;
use support::MemArea;

fn cmd(s: &mut GearSystem, t: u64, c: &str) -> Vec<u8> {
    s.command(t, c.as_bytes())
        .unwrap_or_else(|e| panic!("{c}: {e}"))
}

fn req(op: AreaOp, c: [[Coord; 3]; 2], block: u32, ms: u64) -> AreaRun {
    AreaRun {
        id: 1,
        op,
        corners: Some(c),
        block,
        budget_ms: ms,
    }
}

/// 5x5x1 区域，共 25 格。
const R5: [[Coord; 3]; 2] = [[0, 0, 0], [4, 4, 0]];

fn setup() -> GearSystem {
    let mut s = GearSystem::empty();
    cmd(&mut s, 0, "area_build 1 l1");
    s
}

fn rep(done: u64, changed: u64, energy: u64, ms: u64, stop: Option<AreaStop>) -> AreaReport {
    AreaReport {
        done,
        changed,
        energy_used: energy,
        elapsed_ms: ms,
        stop,
    }
}

#[test]
fn fill_follows_rate_and_upgrades() {
    let (mut s, mut w) = (setup(), MemArea::with(99, 9999));
    // 25 格、1 秒只能做 20 格；耗能 200，背包 99 - 20。
    let r = s.area_run(&req(AreaOp::Fill, R5, 7, 1000), &mut w).unwrap();
    assert_eq!(r, rep(20, 20, 200, 1000, None));
    assert_eq!((w.count(7), w.bag[&7], w.energy), (20, 79, 9799));
    assert_eq!(w.blocks.get(&[3, 4, 0]), Some(&7));
    assert_eq!(w.blocks.get(&[4, 0, 0]), None);
    // 增速件每秒 40，节能件单块 5：再填 25 格，前 20 格已有方块只占时间，实改 5 格。
    cmd(&mut s, 0, "area_upgrade 1 rate");
    cmd(&mut s, 0, "area_upgrade 1 saving");
    assert!(s.command(0, b"area_upgrade 1 saving").is_err());
    let r = s.area_run(&req(AreaOp::Fill, R5, 7, 5000), &mut w).unwrap();
    assert_eq!(r, rep(25, 5, 25, 625, None));
    assert_eq!((w.count(7), w.bag[&7], w.energy), (25, 74, 9774));
    let v = s.snapshot().later.area;
    assert_eq!(
        (v.builders[0].rate, v.builders[0].energy_per_block),
        (40, 5)
    );
    assert_eq!(v.undo_depth, 2);
}

#[test]
fn resource_stops_report_the_gap() {
    let mut s = setup();
    // 缺料：只有 8 块料，停在第 9 格，整个区域还差 25 - 8 = 17。
    let mut w = MemArea::with(8, 9999);
    let r = s.area_run(&req(AreaOp::Fill, R5, 7, 5000), &mut w).unwrap();
    assert_eq!(r, rep(8, 8, 80, 400, Some(AreaStop::Stock { missing: 17 })));
    // 联网存储只在装了取料接口件后才算：没装时联网 10 无用，装后 8 + 10 = 18。
    let mut w = MemArea::with(8, 9999);
    w.net.insert(7, 10);
    let r = s.area_run(&req(AreaOp::Fill, R5, 7, 5000), &mut w).unwrap();
    assert_eq!(r.done, 8);
    let mut w = MemArea::with(8, 9999);
    w.net.insert(7, 10);
    cmd(&mut s, 0, "area_link 1 1");
    let r = s.area_run(&req(AreaOp::Fill, R5, 7, 5000), &mut w).unwrap();
    assert_eq!(
        r,
        rep(18, 18, 180, 900, Some(AreaStop::Stock { missing: 7 }))
    );
    assert_eq!((w.bag[&7], w.net[&7]), (0, 0));
    // 缺能量：200 能量只够 20 块。
    let mut w = MemArea::with(99, 200);
    let r = s.area_run(&req(AreaOp::Fill, R5, 7, 5000), &mut w).unwrap();
    assert_eq!(r, rep(20, 20, 200, 1000, Some(AreaStop::Energy)));
    // 退料空间 12：清除 12 块后停下，剩余 25 - 12 = 13；挖回的方块进了背包。
    let mut w = MemArea::with(0, 9999);
    w.blocks.extend(R5_CELLS.iter().map(|c| (*c, 7)));
    w.bag_room.insert(7, 12);
    let r = s
        .area_run(&req(AreaOp::Clear, R5, 0, 1000), &mut w)
        .unwrap();
    assert_eq!(
        r,
        rep(12, 12, 120, 600, Some(AreaStop::Space { remaining: 13 }))
    );
    assert_eq!((w.count(7), w.bag[&7]), (13, 12));
}

const R5_CELLS: [[Coord; 3]; 25] = {
    let mut out = [[0; 3]; 25];
    let mut i = 0;
    while i < 25 {
        out[i] = [(i / 5) as Coord, (i % 5) as Coord, 0];
        i += 1;
    }
    out
};

#[test]
fn rejections_leave_everything_untouched() {
    let mut s = setup();
    let mut w = MemArea::with(99, 9999);
    // 边长 17 超过一型上限 16；方块编号 0 不能放；区域含未加载区块。
    let wide = [[0, 0, 0], [16, 0, 0]];
    assert!(s
        .area_run(&req(AreaOp::Fill, wide, 7, 1000), &mut w)
        .is_err());
    assert!(s.area_run(&req(AreaOp::Fill, R5, 0, 1000), &mut w).is_err());
    w.unloaded.insert([2, 0, 0]);
    assert!(s.area_run(&req(AreaOp::Fill, R5, 7, 1000), &mut w).is_err());
    assert_eq!((w.blocks.len(), w.bag[&7], w.energy), (0, 99, 9999));
    assert_eq!(s.snapshot().later.area.undo_depth, 0);
    let mut none = req(AreaOp::Fill, R5, 7, 1000);
    none.id = 9;
    assert!(s.area_run(&none, &mut w).is_err());
}

#[test]
fn replace_swaps_blocks_and_needs_both_stock_and_room() {
    let mut s = setup();
    let mut w = MemArea::with(5, 9999);
    // 2 格里是方块 3，替换成 7：每格取 1 个 7、退 1 个 3；空气格不动。
    w.blocks.insert([0, 0, 0], 3);
    w.blocks.insert([1, 0, 0], 3);
    let r = s
        .area_run(
            &req(AreaOp::Replace, [[0, 0, 0], [2, 0, 0]], 7, 1000),
            &mut w,
        )
        .unwrap();
    assert_eq!(r, rep(3, 2, 20, 150, None));
    assert_eq!((w.count(7), w.count(3), w.bag[&7], w.bag[&3]), (2, 0, 3, 2));
}

#[test]
fn undo_checks_blocks_and_inventory() {
    let (mut s, mut w) = (setup(), MemArea::with(99, 9999));
    s.area_run(&req(AreaOp::Fill, R5, 7, 1000), &mut w).unwrap();
    // 撤销退回 20 块料、还原 20 格；能量不退。
    assert_eq!(s.area_undo(&mut w), Ok(20));
    assert_eq!((w.blocks.len(), w.bag[&7], w.energy), (0, 99, 9799));
    assert!(s.area_undo(&mut w).is_err());
    // 作业之后别处改了 (0,0,0)：整条记录保留、什么都不改。
    s.area_run(&req(AreaOp::Fill, R5, 7, 1000), &mut w).unwrap();
    w.blocks.insert([0, 0, 0], 9);
    let (before, bag) = (s.save(), w.bag.clone());
    assert!(s.area_undo(&mut w).is_err());
    assert_eq!((s.save(), w.bag.clone()), (before, bag));
    assert_eq!(s.snapshot().later.area.undo_depth, 1);
    // 清除后背包里的料被用掉，撤销需要收回却不够：拒绝。
    let mut w = MemArea::with(0, 9999);
    w.blocks.insert([0, 0, 0], 7);
    let mut s = setup();
    s.area_run(&req(AreaOp::Clear, [[0, 0, 0], [0, 0, 0]], 0, 1000), &mut w)
        .unwrap();
    w.bag.insert(7, 0);
    assert!(s.area_undo(&mut w).is_err());
    assert_eq!(s.snapshot().later.area.undo_depth, 1);
}

#[test]
fn only_the_last_five_changes_are_kept() {
    let (mut s, mut w) = (setup(), MemArea::with(0, 99_999));
    w.blocks.insert([1, 1, 1], 1);
    for b in 2..=8 {
        w.bag.insert(b, 9);
        let one = [[1, 1, 1], [1, 1, 1]];
        s.area_run(&req(AreaOp::Replace, one, b, 1000), &mut w)
            .unwrap();
    }
    assert_eq!(s.snapshot().later.area.undo_depth, 5);
    assert_eq!(w.blocks[&[1, 1, 1]], 8);
}

#[test]
fn copy_paste_and_stake_selection() {
    let (mut s, mut w) = (setup(), MemArea::with(99, 9999));
    let two = [[0, 0, 0], [1, 1, 0]];
    s.area_run(&req(AreaOp::Fill, two, 7, 1000), &mut w)
        .unwrap();
    let spent = w.energy;
    // 复制不耗料不耗能不耗时。
    let r = s
        .area_run(&req(AreaOp::Copy, two, 0, 1000), &mut w)
        .unwrap();
    assert_eq!((r, w.energy), (rep(4, 0, 0, 0, None), spent));
    assert_eq!(s.snapshot().later.area.clip_dims, Some([2, 2, 1]));
    // 粘贴取最小角 (10,0,0) 为锚点，2x2 共 4 块耗能 40、用时 200 毫秒。
    let r = s
        .area_run(
            &req(AreaOp::Paste, [[10, 0, 0], [10, 0, 0]], 0, 1000),
            &mut w,
        )
        .unwrap();
    assert_eq!(r, rep(4, 4, 40, 200, None));
    assert_eq!((w.count(7), w.blocks.get(&[11, 1, 0])), (8, Some(&7)));
    // 测绘桩：恰好两根才出选区。(0,0,0)-(2,1,0) 共 6 格，4 格已有方块，实改 2 格。
    let mut st = req(AreaOp::Fill, two, 5, 1000);
    st.corners = None;
    cmd(&mut s, 0, "area_stake 0 0 0");
    assert!(s.area_run(&st, &mut w).is_err());
    cmd(&mut s, 0, "area_stake 2 1 0");
    w.bag.insert(5, 9);
    let r = s.area_run(&st, &mut w).unwrap();
    assert_eq!((r.done, r.changed, w.count(5)), (6, 2, 2));
    // 没有复制记录时粘贴报错。
    assert!(setup()
        .area_run(&req(AreaOp::Paste, two, 0, 1000), &mut w)
        .is_err());
}

#[test]
fn tape_line_expires_and_state_roundtrips() {
    let (mut s, mut w) = (setup(), MemArea::with(99, 9999));
    let m = cmd(&mut s, 1_000, "area_measure 0 0 0 3 4 5");
    assert_eq!(m, b"dist=[3, 4, 5];size=[4, 5, 6];vol=120");
    assert!(s.snapshot().later.area.dotted_visible);
    cmd(&mut s, 60_999, "area_stake_clear");
    assert!(s.snapshot().later.area.dotted_visible);
    cmd(&mut s, 61_000, "area_stake_clear");
    assert!(!s.snapshot().later.area.dotted_visible);
    cmd(&mut s, 61_000, "area_stake 1 2 3");
    cmd(&mut s, 61_000, "area_upgrade 1 rate");
    cmd(&mut s, 61_000, "area_link 1 1");
    s.area_run(&req(AreaOp::Fill, R5, 7, 1000), &mut w).unwrap();
    s.area_run(&req(AreaOp::Copy, [[0, 0, 0], [1, 0, 0]], 0, 1000), &mut w)
        .unwrap();
    let r = s.restore(s.version(), &s.save()).unwrap();
    assert_eq!(r.snapshot(), s.snapshot());
    assert_eq!(r.save(), s.save());
    let mut bad = s.save();
    bad.push(0);
    assert!(s.restore(s.version(), &bad).is_err());
    assert_eq!(w.energy(), 9999 - 250);
}
