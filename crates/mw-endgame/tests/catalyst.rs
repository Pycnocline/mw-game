//! 终局 03 设计篇的验收样例。
use mw_endgame::catalyst::*;

fn forge(mode: Mode, cat: u64, parallel: u32) -> Forge {
    let mut f = Forge::new(parallel, 1, cat, 1_000_000);
    f.converge_array = true;
    assert!(f.set_mode(mode));
    f
}

fn run(mode: Mode, parallel: u32) -> Forge {
    let mut f = forge(mode, 100_000, parallel);
    f.waiting = 10;
    while f.done < 10 {
        f.advance(1_000);
    }
    f
}

#[test]
fn net_loss() {
    let n = run(Mode::Normal, 1);
    assert_eq!(n.consumed_ml, 10_000);
    assert_eq!(n.clock_ms, 200_000);
    let c = run(Mode::Converge, 1);
    assert_eq!(c.consumed_ml, 6_000);
    assert_eq!(c.clock_ms, 100_000);
    assert_eq!(Mode::Normal.net_loss_ml() * 10, 1_000);
    assert_eq!(Mode::Converge.net_loss_ml() * 10, 300);
}

#[test]
fn last_regen_times() {
    let mut f = forge(Mode::Normal, 100_000, 1);
    f.waiting = 10;
    f.advance(209_000);
    assert_eq!((f.residue_ml, f.catalyst_ml), (0, 100_000 - 10_000 + 9_000));
    let mut f = forge(Mode::Normal, 100_000, 1);
    f.waiting = 10;
    f.advance(208_999);
    assert!(f.residue_ml > 0);

    let mut f = forge(Mode::Converge, 100_000, 1);
    f.waiting = 10;
    f.advance(111_399);
    assert!(f.residue_ml > 0);
    f.advance(1);
    assert_eq!(f.residue_ml, 0);
}

#[test]
fn startup_stock_and_preview() {
    let mut f = forge(Mode::Normal, 2_000, 1);
    let p = f.preview(3);
    assert_eq!(p.waits, vec![(3, 1_000)]);
    assert_eq!(p.finish_ms, 61_000);
    f.waiting = 3;
    f.advance(20_000);
    assert_eq!((f.catalyst_ml, f.done), (0, 1));
    f.advance(9_000);
    assert_eq!(f.catalyst_ml, 900);
    f.advance(11_000);
    assert_eq!(f.blocked(), Some(Blocked::Catalyst { missing_ml: 100 }));
    f.advance(1_000);
    assert_eq!(f.starts, vec![0, 20_000, 41_000]);
    f.advance(20_000);
    assert_eq!(f.done, 3);
    assert_eq!(f.clock_ms, 61_000);
    assert!(forge(Mode::Normal, 2_100, 1).preview(3).waits.is_empty());
}

#[test]
fn residue_tank_full() {
    let mut f = Forge::new(1, 1, 5_000, 500);
    f.waiting = 1;
    assert_eq!(f.blocked(), Some(Blocked::ResidueSpace { missing_ml: 400 }));
    f.advance(1_000);
    assert_eq!((f.catalyst_ml, f.in_flight()), (5_000, 0));
    f.converge_array = true;
    assert!(f.set_mode(Mode::Converge));
    assert_eq!(f.blocked(), Some(Blocked::ResidueSpace { missing_ml: 70 }));
}

#[test]
fn converge_needs_array_and_idle() {
    let mut f = Forge::new(1, 1, 5_000, 10_000);
    assert!(!f.set_mode(Mode::Converge));
    f.converge_array = true;
    f.waiting = 1;
    f.advance(1);
    assert!(!f.set_mode(Mode::Converge));
}

/// 手算：攒满 7,200,000 毫秒；半程 500‰ 时每批 800、返还 735。停机 60 秒不掉，之后两倍速退。
#[test]
fn focus_builds_while_running_and_drains_after_the_grace() {
    use mw_endgame::catalyst_focus::Focus;
    let mut f = Focus::default();
    f.run(3_600_000);
    assert_eq!(f.permille(), 500);
    let half = Mode::Focus(f.permille());
    assert_eq!((half.cost_ml(), half.residue_ml()), (800, 735));
    f.run(10_000_000);
    assert_eq!(f.permille(), 1_000);
    let full = Mode::Focus(1_000);
    assert_eq!((full.cost_ml(), full.residue_ml()), (600, 570));
    f.rest(60_000);
    assert_eq!(f.permille(), 1_000);
    // 分几段停和一次停一样：再停 1,800,000 毫秒退掉 3,600,000。
    for _ in 0..1_800 {
        f.rest(1_000);
    }
    assert_eq!(f.permille(), 500);
    f.rest(1_800_000);
    assert_eq!(f.permille(), 0);
}

/// 省液节点：常规一批 900 毫升，返还 810。
#[test]
fn thrift_takes_a_tenth_less_catalyst() {
    let mut f = Forge::new(1, 0, 900, 10_000);
    f.thrift = true;
    assert_eq!(f.batch_ml(), (900, 810));
    assert_eq!(f.blocked(), None);
}
