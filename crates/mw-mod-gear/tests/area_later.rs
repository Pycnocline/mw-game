//! 区域建造器后期组经 `GearSystem` 命令走通。期望值按规则常量手算：一型每边上限 16、每秒 20 块、
//! 单块耗能 10；增速件速率翻倍；节能件耗能减半；撤销只留 5 条并复核格子版本；虚线停留 60000 毫秒。

use mw_mod_gear::GearSystem;
use mw_runtime::System;

fn run(s: &mut GearSystem, t: u64, c: &str) -> Vec<u8> {
    s.command(t, c.as_bytes())
        .unwrap_or_else(|e| panic!("{c}: {e}"))
}

/// 解出 (完成块数, 耗能, 毫秒, 停止标签, 停止细节)。
fn outcome(b: &[u8]) -> (u64, u64, u64, u8, u64) {
    let n = |i: usize| u64::from_le_bytes(b[i..i + 8].try_into().unwrap());
    (n(0), n(8), n(16), b[24], n(25))
}

/// 一型建造器在 5x5x1 区域上的作业：大量资源，只改变其中一项。
fn go(s: &mut GearSystem, op: &str, ms: u64, stock: u64, space: u64, energy: u64) -> Vec<u8> {
    run(
        s,
        0,
        &format!("area_run 1 {op} 0 0 0 4 4 0 7 {ms} {stock} {space} 0 0 {energy}"),
    )
}

fn setup() -> GearSystem {
    let mut s = GearSystem::empty();
    run(&mut s, 0, "area_build 1 l1");
    s
}

#[test]
fn fill_follows_rate_and_upgrades() {
    let mut s = setup();
    // 25 块、1 秒只能做 20 块；耗能 200。
    assert_eq!(
        outcome(&go(&mut s, "fill", 1000, 99, 0, 9999)),
        (20, 200, 1000, 0, 0)
    );
    assert_eq!(s.snapshot().later.area.cells.len(), 20);
    // 增速件：每秒 40，再做 25 块需 625 毫秒向上取整为 ceil(25000/40)=625，已有 20 块不变，只多 5 格。
    run(&mut s, 0, "area_upgrade 1 rate");
    run(&mut s, 0, "area_upgrade 1 saving");
    assert!(s.command(0, b"area_upgrade 1 saving").is_err());
    assert_eq!(
        outcome(&go(&mut s, "fill", 5000, 99, 0, 9999)),
        (25, 125, 625, 0, 0)
    );
    let v = s.snapshot().later.area;
    assert_eq!(
        (
            v.builders[0].rate,
            v.builders[0].energy_per_block,
            v.cells.len()
        ),
        (40, 5, 25)
    );
    assert_eq!(v.undo_depth, 2);
}

#[test]
fn resource_stops_report_the_gap() {
    let mut s = setup();
    // 缺料：只有 8 块料，整个区域还差 25 - 8 = 17。
    assert_eq!(
        outcome(&go(&mut s, "fill", 5000, 8, 0, 9999)),
        (8, 80, 400, 1, 17)
    );
    // 联网存储只在装了取料接口件后才算：没装时联网 10 无用，装后 8 + 10 = 18。
    let net = "area_run 1 fill 0 0 0 4 4 0 7 5000 8 0 10 0 9999";
    assert_eq!(outcome(&run(&mut s, 0, net)).0, 8);
    run(&mut s, 0, "area_link 1 1");
    assert_eq!(outcome(&run(&mut s, 0, net)), (18, 180, 900, 1, 7));
    // 缺能量：200 能量只够 20 块。
    assert_eq!(outcome(&go(&mut s, "fill", 5000, 99, 0, 200)).3, 3);
    // 退料空间 12：清除 12 块后停下，剩余 25 - 12 = 13。
    assert_eq!(
        outcome(&go(&mut s, "clear", 1000, 0, 12, 9999)),
        (12, 120, 600, 2, 13)
    );
    // 边长超过一型上限 16：拒绝。
    assert!(s
        .command(0, b"area_run 1 fill 0 0 0 16 0 0 7 1000 99 0 0 0 9999")
        .is_err());
}

#[test]
fn undo_checks_cell_versions() {
    let mut s = setup();
    go(&mut s, "fill", 1000, 99, 0, 9999);
    assert_eq!(
        u32::from_le_bytes(run(&mut s, 0, "area_undo").try_into().unwrap()),
        20
    );
    assert!(s.snapshot().later.area.cells.is_empty());
    assert!(s.command(0, b"area_undo").is_err());
    // 作业之后别处又改了 (0,0,0)，版本变成 2：整条记录保留、什么都不改。
    go(&mut s, "fill", 1000, 99, 0, 9999);
    run(&mut s, 0, "area_cell 0 0 0 9");
    let before = s.save();
    assert!(s.command(0, b"area_undo").is_err());
    assert_eq!(s.save(), before);
    assert_eq!(s.snapshot().later.area.undo_depth, 1);
    // 只留最近 5 条：连做 7 次，每次替换成不同方块。
    for b in 1..=7 {
        run(
            &mut s,
            0,
            &format!("area_run 1 replace 1 1 1 1 1 1 {b} 1000 9 9 0 0 99"),
        );
    }
    assert_eq!(s.snapshot().later.area.undo_depth, 5);
}

#[test]
fn copy_paste_and_stake_selection() {
    let mut s = setup();
    run(&mut s, 0, "area_run 1 fill 0 0 0 1 1 0 3 1000 9 0 0 0 99");
    // 复制不耗料不耗能不耗时；粘贴取区域最小角为锚点 (10,0,0)，2x2 共 4 块耗能 40。
    assert_eq!(
        outcome(&run(
            &mut s,
            0,
            "area_run 1 copy 0 0 0 1 1 0 0 1000 0 0 0 0 0"
        )),
        (4, 0, 0, 0, 0)
    );
    assert_eq!(s.snapshot().later.area.clip_dims, Some([2, 2, 1]));
    assert_eq!(
        outcome(&run(
            &mut s,
            0,
            "area_run 1 paste 10 0 0 10 0 0 0 1000 9 0 0 0 99"
        )),
        (4, 40, 200, 0, 0)
    );
    let cells = s.snapshot().later.area.cells;
    assert_eq!(cells.len(), 8);
    assert!(cells.contains(&([11, 1, 0], 3, 1)));
    // 测绘桩：恰好两根才出选区。
    run(&mut s, 0, "area_stake 0 0 0");
    assert!(s
        .command(0, b"area_run 1 fill stakes 5 1000 9 0 0 0 99")
        .is_err());
    run(&mut s, 0, "area_stake 2 1 0");
    assert_eq!(
        outcome(&run(&mut s, 0, "area_run 1 fill stakes 5 1000 9 0 0 0 99")).0,
        6
    );
}

#[test]
fn tape_line_expires_and_state_roundtrips() {
    let mut s = setup();
    let m = run(&mut s, 1_000, "area_measure 0 0 0 3 4 5");
    assert_eq!(m, b"dist=[3, 4, 5];size=[4, 5, 6];vol=120");
    assert!(s.snapshot().later.area.dotted_visible);
    run(&mut s, 60_999, "area_stake_clear");
    assert!(s.snapshot().later.area.dotted_visible);
    run(&mut s, 61_000, "area_stake_clear");
    assert!(!s.snapshot().later.area.dotted_visible);
    run(&mut s, 61_000, "area_stake 1 2 3");
    run(&mut s, 61_000, "area_upgrade 1 rate");
    run(&mut s, 61_000, "area_link 1 1");
    run(
        &mut s,
        61_000,
        "area_run 1 fill 0 0 0 4 4 0 7 1000 99 0 0 0 9999",
    );
    run(
        &mut s,
        61_000,
        "area_run 1 copy 0 0 0 1 0 0 0 1000 0 0 0 0 0",
    );
    let r = s.restore(s.version(), &s.save()).unwrap();
    assert_eq!(r.snapshot(), s.snapshot());
    assert_eq!(r.save(), s.save());
    let mut bad = s.save();
    bad.push(0);
    assert!(s.restore(s.version(), &bad).is_err());
}
