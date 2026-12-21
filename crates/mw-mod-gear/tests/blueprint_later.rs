//! 蓝图与投影后期组经 `GearSystem` 走通，世界与库存由内存宿主提供。期望值按规则手算：
//! 扫描顺序 y、z、x；顺时针转 90 度时 (x, z) -> (sz-1-z, x)、朝向加 1；
//! 材料清单缺口 = 需要 - 已放 - 背包 - 仓库。

mod support;

use mw_mod_gear::host::{ProjectionState, ProjectionTally};
use mw_mod_gear::GearSystem;
use mw_runtime::System;
use support::MemBp;

fn run(s: &mut GearSystem, c: &str) -> Vec<u8> {
    s.command(0, c.as_bytes())
        .unwrap_or_else(|e| panic!("{c}: {e}"))
}

fn text(b: Vec<u8>) -> String {
    String::from_utf8(b).unwrap()
}

fn put(w: &mut MemBp, p: [i32; 3], id: &str, f: u8) {
    w.blocks.insert(p, (id.into(), f));
}

/// 世界里放两块石头与一块玻璃，扫描 2x2x1 选区存成“hut”。
fn scanned() -> (GearSystem, MemBp) {
    let (mut s, mut w) = (GearSystem::empty(), MemBp::default());
    put(&mut w, [0, 0, 0], "base:stone", 0);
    put(&mut w, [1, 0, 0], "base:stone", 1);
    put(&mut w, [0, 1, 0], "base:glass", 2);
    s.bp_scan("hut", "alice", false, [[1, 1, 0], [0, 0, 0]], &w)
        .unwrap();
    (s, w)
}

#[test]
fn scan_exports_text_blueprint_and_keeps_author() {
    let (mut s, mut w) = scanned();
    // y 最慢、再 z、再 x：y0 为 石、石，y1 为 玻璃、空。
    let want = r#"{"version":1,"name":"hut","author":"alice","size":[2,2,1],"palette":["base:stone","base:glass"],"cells":[1,1,2,0],"facings":[0,1,2,0],"configs":{}}"#;
    assert_eq!(text(run(&mut s, "bp_export hut")), want);
    assert_eq!(text(run(&mut s, "bp_share hut")), want);
    let one = [[0, 0, 0], [0, 0, 0]];
    assert!(s.bp_scan("hut", "bob", false, one, &w).is_err());
    s.bp_scan("hut", "bob", true, one, &w).unwrap();
    assert!(text(run(&mut s, "bp_export hut")).contains(r#""author":"bob""#));
    assert!(s.command(0, b"bp_export none").is_err());
    // 选区含未加载区块、或超过格数上限：拒绝，蓝图册不变。
    w.unloaded.insert([1, 0, 0]);
    assert!(s
        .bp_scan("new", "a", false, [[0, 0, 0], [1, 1, 0]], &w)
        .is_err());
    assert!(s
        .bp_scan("big", "a", false, [[0, 0, 0], [32, 32, 32]], &w)
        .is_err());
    assert_eq!(s.snapshot().later.blueprint.names, ["hut"]);
}

#[test]
fn import_validates_and_book_holds_sixteen() {
    let mut s = GearSystem::empty();
    let one = |n: &str| {
        format!(
            r#"bp_import save_as {{"version":1,"name":"{n}","author":"a","size":[1,1,1],"palette":["base:stone"],"cells":[1],"facings":[0],"configs":{{}}}}"#
        )
    };
    for i in 0..16 {
        run(&mut s, &one(&format!("n{i}")));
    }
    assert!(s.command(0, one("n16").as_bytes()).is_err());
    assert!(s.command(0, one("n3").as_bytes()).is_err());
    run(&mut s, &one("n3").replace("save_as", "overwrite"));
    assert_eq!(s.snapshot().later.blueprint.names.len(), 16);
    // 高版本与格数不符都拒绝，册内不变。
    let newer = one("x").replace(r#""version":1"#, r#""version":2"#);
    let short = one("y").replace(r#""cells":[1]"#, r#""cells":[]"#);
    for bad in [newer, short, "bp_import save_as nope".to_string()] {
        assert!(s.command(0, bad.as_bytes()).is_err());
    }
    run(&mut s, "bp_switch n7");
    assert_eq!(s.snapshot().later.blueprint.current.as_deref(), Some("n7"));
    assert!(s.command(0, b"bp_switch zz").is_err());
}

fn tally(total: u32, shown: u32, missing: u32, wrong: u32) -> ProjectionTally {
    ProjectionTally {
        total,
        shown,
        missing,
        wrong,
    }
}

#[test]
fn projection_transform_status_layers_and_materials() {
    let (mut s, mut w) = scanned();
    assert!(s.bp_status(&w).is_err());
    // 转 1 次、不翻转、原点 (10,0,0)：石 (10,0,0) 朝 1、石 (10,0,1) 朝 2、玻璃 (10,1,0) 朝 3。
    run(&mut s, "bp_load hut 1 0 10 0 0");
    put(&mut w, [10, 0, 0], "base:stone", 1);
    put(&mut w, [10, 0, 1], "base:dirt", 0);
    let v = s.snapshot().later.blueprint;
    assert_eq!((v.layers, v.layer, v.mode.as_str()), (2, 0, "all"));
    let cells = s.bp_projection(&w).unwrap();
    let at = |p| cells.iter().find(|c| c.pos == p).unwrap();
    assert_eq!(
        (
            at([10, 0, 0]).state,
            at([10, 0, 1]).state,
            at([10, 1, 0]).state
        ),
        (
            ProjectionState::Correct,
            ProjectionState::Wrong,
            ProjectionState::Missing
        )
    );
    assert_eq!((at([10, 0, 1]).facing, at([10, 1, 0]).facing), (2, 3));
    // 一块放对、一块放错、玻璃缺失。
    assert_eq!(s.bp_status(&w), Ok(tally(3, 3, 1, 1)));
    assert_eq!(run(&mut s, "bp_mode"), b"layer");
    assert_eq!(s.bp_status(&w), Ok(tally(3, 2, 1, 1)));
    assert_eq!(
        u32::from_le_bytes(run(&mut s, "bp_layer 5").try_into().unwrap()),
        1
    );
    assert_eq!(s.bp_status(&w), Ok(tally(3, 1, 1, 1)));
    assert_eq!(run(&mut s, "bp_mode"), b"errors");
    assert_eq!(s.bp_status(&w), Ok(tally(3, 2, 1, 1)));
    // 放对的方块被拆掉后，状态实时变化：三格都出错。
    w.blocks.remove(&[10, 0, 0]);
    assert_eq!(s.bp_status(&w), Ok(tally(3, 3, 2, 1)));
    put(&mut w, [10, 0, 0], "base:stone", 1);
    // 清单：石需要 2、放对 1、背包 1；玻璃需要 1、仓库 5。
    w.bag.insert("base:stone".into(), 1);
    w.house.insert("base:glass".into(), 5);
    let m = s.bp_materials(&w).unwrap();
    let rows: Vec<_> = m
        .rows
        .iter()
        .map(|r| {
            (
                r.block.as_str(),
                r.need,
                r.placed,
                r.in_backpack,
                r.in_warehouse,
            )
        })
        .collect();
    assert_eq!(
        rows,
        [("base:glass", 1, 0, 0, 5), ("base:stone", 2, 1, 1, 0)]
    );
    assert!(m.buy.is_empty());
    let short = [("base:glass".to_string(), 1), ("base:stone".to_string(), 1)];
    assert_eq!(m.short, short);
    w.bag.clear();
    w.house.clear();
    let buy = s.bp_materials(&w).unwrap().buy;
    assert_eq!(buy, short);
    // 越界的旋转次数拒绝；卸载后再读状态报错。
    assert!(s.command(0, b"bp_load hut 4 0 0 0 0").is_err());
    run(&mut s, "bp_unload");
    assert!(s.bp_status(&w).is_err());
}

#[test]
fn unload_remembers_place_and_display_is_clamped() {
    let (mut s, _) = scanned();
    run(&mut s, "bp_load hut 3 1 5 6 7");
    run(&mut s, "bp_unload");
    let v = s.snapshot().later.blueprint;
    assert!(v.loaded.is_none());
    let r = v.remembered.unwrap();
    assert_eq!((r.quarter_turns, r.mirror, r.offset), (3, true, [5, 6, 7]));
    run(&mut s, "bp_reload");
    assert_eq!(
        s.snapshot().later.blueprint.loaded.unwrap().offset,
        [5, 6, 7]
    );
    run(&mut s, "bp_display opacity 150");
    run(&mut s, "bp_display visible 0");
    run(&mut s, "bp_display highlight 0");
    let v = s.snapshot().later.blueprint;
    assert_eq!(
        (v.opacity, v.visible, v.highlight_missing),
        (100, false, false)
    );
    assert!(s.command(0, b"bp_display colour 1").is_err());
}

#[test]
fn blueprint_state_roundtrips_and_rejects_garbage() {
    let (mut s, _) = scanned();
    run(&mut s, "bp_switch hut");
    run(&mut s, "bp_load hut 2 1 -3 4 5");
    run(&mut s, "bp_mode");
    run(&mut s, "bp_layer 1");
    run(&mut s, "bp_display opacity 70");
    let r = s.restore(s.version(), &s.save()).unwrap();
    assert_eq!(r.snapshot(), s.snapshot());
    assert_eq!(r.save(), s.save());
    assert_eq!(r.snapshot().later.blueprint.opacity, 70);
    let mut bad = s.save();
    bad.push(0);
    assert!(s.restore(s.version(), &bad).is_err());
}
