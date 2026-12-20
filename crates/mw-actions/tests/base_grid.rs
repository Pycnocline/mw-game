//! 合成格：格点选与退回背包，规则同副手格，账为空。
mod basekit;

use basekit::*;
use mw_actions::{Action, InvOp};

fn inv(kind: u8, slot: u16, slot2: u16, button: u8) -> Action {
    Action::Inv(InvOp {
        kind,
        slot,
        slot2,
        button,
    })
}

fn run(w: &mut World, a: Action) -> Result<mw_runtime::action::Ledger, mw_runtime::action::Reject> {
    let req = w.request(ME, a);
    w.exec(&req).map(|o| o.ledger)
}

fn cell(w: &World, i: usize) -> Option<(String, u32)> {
    let s = w.players.core(ME).unwrap().active().grid.get(i)?;
    Some((w.reg.get(s.item).key.clone(), s.count))
}

#[test]
fn grid_clicks_move_stacks_between_the_cursor_and_the_cells() {
    let mut w = World::new();
    w.join(ME, &[]);
    w.set_cursor(ME, "dirt", 5);
    let out = run(&mut w, inv(4, 4, 4, 1)).unwrap();
    assert!(out.0.is_empty());
    assert_eq!(cell(&w, 4), Some(("dirt".into(), 1)));
    assert_eq!(w.cursor(ME), Some(("dirt".into(), 4)));
    run(&mut w, inv(4, 4, 4, 0)).unwrap();
    assert_eq!(cell(&w, 4), Some(("dirt".into(), 5)));
    assert_eq!(w.cursor(ME), None);
    run(&mut w, inv(4, 4, 4, 2)).unwrap();
    assert_eq!(cell(&w, 4), None);
    assert_eq!(w.count_in_inv(ME, "dirt"), 5);
}

#[test]
fn cells_beyond_the_grid_are_refused_without_a_trace() {
    let mut w = World::new();
    w.join(ME, &[("dirt", 3)]);
    w.set_cursor(ME, "cobble", 2);
    let before = w.digest();
    assert!(run(&mut w, inv(4, 9, 4, 0)).is_err());
    assert_eq!(w.digest(), before);
}

#[test]
fn clearing_returns_everything_that_fits_and_keeps_the_rest_in_the_grid() {
    let mut w = World::new();
    w.join(ME, &[]);
    let mut core = w.players.core(ME).unwrap().clone();
    let (dirt, stone) = (w.stack("dirt", 7), w.stack("stone", 3));
    core.active_mut().grid.set(0, Some(dirt));
    core.active_mut().grid.set(8, Some(stone));
    // 主背包塞满别的东西，只给泥土留一个能并进去的堆。
    let filler = w.stack("cobble", 64);
    for i in 1..core.active().inv.len() {
        core.active_mut().inv.set(i, Some(filler));
    }
    core.active_mut().inv.set(0, Some(w.stack("dirt", 1)));
    w.players.insert(ME, core, 0);
    let out = run(&mut w, inv(7, 0, 0, 0)).unwrap();
    assert!(out.0.is_empty());
    assert_eq!(cell(&w, 0), None);
    assert_eq!(cell(&w, 8), Some(("stone".into(), 3)), "放不下的留在格里");
    assert_eq!(w.count_in_inv(ME, "dirt"), 8);
}
