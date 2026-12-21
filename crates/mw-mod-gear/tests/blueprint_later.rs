//! 蓝图与投影后期组经 `GearSystem` 命令走通。期望值按规则手算：扫描顺序 y、z、x；
//! 顺时针转 90 度时 (x, z) -> (sz-1-z, x)、朝向加 1；材料清单缺口 = 需要 - 已放 - 背包 - 仓库。

use mw_mod_gear::GearSystem;
use mw_runtime::System;

fn run(s: &mut GearSystem, c: &str) -> Vec<u8> {
    s.command(0, c.as_bytes())
        .unwrap_or_else(|e| panic!("{c}: {e}"))
}

fn text(b: Vec<u8>) -> String {
    String::from_utf8(b).unwrap()
}

/// 账本里放两块石头与一块玻璃，扫描 2x2x1 选区存成“hut”。
fn scanned() -> GearSystem {
    let mut s = GearSystem::empty();
    run(&mut s, "bp_cell 0 0 0 base:stone 0");
    run(&mut s, "bp_cell 1 0 0 base:stone 1");
    run(&mut s, "bp_cell 0 1 0 base:glass 2");
    run(&mut s, "bp_scan hut alice save_as 1 1 0 0 0 0");
    s
}

#[test]
fn scan_exports_text_blueprint_and_keeps_author() {
    let mut s = scanned();
    // y 最慢、再 z、再 x：y0 为 石、石，y1 为 玻璃、空。
    let want = r#"{"version":1,"name":"hut","author":"alice","size":[2,2,1],"palette":["base:stone","base:glass"],"cells":[1,1,2,0],"facings":[0,1,2,0],"configs":{}}"#;
    assert_eq!(text(run(&mut s, "bp_export hut")), want);
    assert_eq!(text(run(&mut s, "bp_share hut")), want);
    assert!(s
        .command(0, b"bp_scan hut bob save_as 0 0 0 0 0 0")
        .is_err());
    run(&mut s, "bp_scan hut bob overwrite 0 0 0 0 0 0");
    assert!(text(run(&mut s, "bp_export hut")).contains(r#""author":"bob""#));
    assert!(s.command(0, b"bp_export none").is_err());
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

#[test]
fn projection_transform_status_layers_and_materials() {
    let mut s = scanned();
    // 转 1 次、不翻转、原点 (10,0,0)：石 (10,0,0) 朝 1、石 (10,0,1) 朝 2、玻璃 (10,1,0) 朝 3。
    run(&mut s, "bp_load hut 1 0 10 0 0");
    run(&mut s, "bp_cell 10 0 0 base:stone 1");
    run(&mut s, "bp_cell 10 0 1 base:dirt 0");
    let v = s.snapshot().later.blueprint;
    assert_eq!((v.layers, v.layer, v.mode.as_str()), (2, 0, "all"));
    // 一块放对、一块放错、玻璃缺失。
    assert_eq!(
        text(run(&mut s, "bp_status")),
        "total=3;shown=3;missing=1;wrong=1"
    );
    assert_eq!(run(&mut s, "bp_mode"), b"layer");
    assert_eq!(
        text(run(&mut s, "bp_status")),
        "total=3;shown=2;missing=1;wrong=1"
    );
    assert_eq!(
        u32::from_le_bytes(run(&mut s, "bp_layer 5").try_into().unwrap()),
        1
    );
    assert_eq!(
        text(run(&mut s, "bp_status")),
        "total=3;shown=1;missing=1;wrong=1"
    );
    assert_eq!(run(&mut s, "bp_mode"), b"errors");
    assert_eq!(
        text(run(&mut s, "bp_status")),
        "total=3;shown=2;missing=1;wrong=1"
    );
    assert_eq!(
        u32::from_le_bytes(run(&mut s, "bp_layer -9").try_into().unwrap()),
        0
    );
    // 清单：石需要 2、放对 1、背包 1；玻璃需要 1、仓库 5。缺口都为 0。
    let rows = text(run(&mut s, "bp_materials base:stone=1 base:glass=5"));
    assert_eq!(
        rows,
        "base:glass 1 0 0 5\nbase:stone 2 1 1 0\nbuy:\nshort:base:glass=1,base:stone=1"
    );
    assert!(text(run(&mut s, "bp_materials - -")).contains("buy:base:glass=1,base:stone=1"));
    // 没有投影时报错；越界的旋转次数拒绝。
    assert!(s.command(0, b"bp_load hut 4 0 0 0 0").is_err());
    run(&mut s, "bp_unload");
    assert!(s.command(0, b"bp_status").is_err());
}

#[test]
fn unload_remembers_place_and_display_is_clamped() {
    let mut s = scanned();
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
    let mut s = scanned();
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
