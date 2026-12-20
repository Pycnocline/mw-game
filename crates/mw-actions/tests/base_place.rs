//! 从光标向一格放下若干件：拖放分配到不连续格时每格一条。
mod basekit;

use basekit::*;
use mw_actions::{Action, InvOp};

fn place(slot: u16, section: u16, n: u8) -> Action {
    Action::Inv(InvOp {
        kind: 8,
        slot,
        slot2: section,
        button: n,
    })
}

fn run(w: &mut World, a: Action) -> Result<(), mw_runtime::action::Reject> {
    let req = w.request(ME, a);
    w.exec(&req).map(|o| assert!(o.ledger.0.is_empty()))
}

#[test]
fn scattered_cells_each_take_their_share_and_the_cursor_shrinks() {
    let mut w = World::new();
    w.join(ME, &[]);
    w.set_cursor(ME, "dirt", 9);
    run(&mut w, place(3, 5, 3)).unwrap();
    run(&mut w, place(7, 5, 3)).unwrap();
    run(&mut w, place(0, 4, 3)).unwrap();
    assert_eq!(w.cursor(ME), None);
    assert_eq!(w.count_in_inv(ME, "dirt"), 6);
    assert_eq!(
        w.players
            .core(ME)
            .unwrap()
            .active()
            .grid
            .get(0)
            .map(|s| s.count),
        Some(3)
    );
}

#[test]
fn bad_places_are_refused_without_a_trace() {
    let mut w = World::new();
    w.join(ME, &[("stone", 5)]);
    w.set_cursor(ME, "dirt", 4);
    let before = w.digest();
    for bad in [
        place(0, 5, 1),  // 格里是别的物品
        place(3, 5, 5),  // 光标上不够
        place(3, 5, 0),  // 件数为零
        place(3, 9, 1),  // 选区无效
        place(99, 5, 1), // 格号越界
        place(0, 2, 1),  // 升级槽不收泥土
    ] {
        assert!(run(&mut w, bad).is_err());
        assert_eq!(w.digest(), before);
    }
}

#[test]
fn a_cell_that_would_overflow_the_stack_is_refused() {
    let mut w = World::new();
    w.join(ME, &[("dirt", 62)]);
    w.set_cursor(ME, "dirt", 4);
    assert!(run(&mut w, place(0, 5, 3)).is_err());
    run(&mut w, place(0, 5, 2)).unwrap();
    assert_eq!(w.cursor(ME), Some(("dirt".into(), 2)));
}
