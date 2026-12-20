//! 副手格与收纳包格的点选：与界面同一套规则，账为空，拒绝不留痕。
mod basekit;

use basekit::*;
use mw_actions::{Action, InvOp};

fn section(slot: u16, section: u16, button: u8) -> Action {
    Action::Inv(InvOp {
        kind: 4,
        slot,
        slot2: section,
        button,
    })
}

fn off(w: &World) -> Option<(String, u32)> {
    let s = w.players.core(ME).unwrap().active().off.get(0)?;
    Some((w.reg.get(s.item).key.clone(), s.count))
}

#[test]
fn left_click_swaps_the_cursor_with_the_offhand() {
    let mut w = World::new();
    w.join(ME, &[]);
    w.set_cursor(ME, "dirt", 5);
    let req = w.request(ME, section(0, 0, 0));
    let out = w.exec(&req).unwrap();
    assert_eq!(off(&w), Some(("dirt".into(), 5)));
    assert_eq!(w.cursor(ME), None);
    assert!(out.ledger.0.is_empty(), "只在玩家自己的格子之间移动");
    w.set_cursor(ME, "cobble", 2);
    let req = w.request(ME, section(0, 0, 0));
    w.exec(&req).unwrap();
    assert_eq!(off(&w), Some(("cobble".into(), 2)));
    assert_eq!(w.cursor(ME), Some(("dirt".into(), 5)));
}

#[test]
fn right_click_places_one_and_quick_move_returns_the_stack() {
    let mut w = World::new();
    w.join(ME, &[]);
    w.set_cursor(ME, "dirt", 5);
    let req = w.request(ME, section(0, 0, 1));
    w.exec(&req).unwrap();
    assert_eq!(off(&w), Some(("dirt".into(), 1)));
    assert_eq!(w.cursor(ME), Some(("dirt".into(), 4)));
    let req = w.request(ME, section(0, 0, 2));
    w.exec(&req).unwrap();
    assert_eq!(off(&w), None);
    assert_eq!(w.count_in_inv(ME, "dirt"), 1);
}

#[test]
fn bad_sections_and_slots_are_refused_without_a_trace() {
    let mut w = World::new();
    w.join(ME, &[("dirt", 3)]);
    w.set_cursor(ME, "cobble", 2);
    let before = w.digest();
    for bad in [
        section(0, 9, 0),
        section(60, 0, 0),
        section(0, 0, 7),
        section(0, 1, 0),
    ] {
        let req = w.request(ME, bad);
        assert!(w.exec(&req).is_err(), "{bad:?}");
    }
    assert_eq!(w.digest(), before);
}

fn inv_op(kind: u8, slot: u16) -> Action {
    Action::Inv(InvOp {
        kind,
        slot,
        slot2: 0,
        button: 0,
    })
}

#[test]
fn sorting_matches_the_interface_and_skips_locked_slots() {
    let mut w = World::new();
    w.join(ME, &[]);
    let mut core = w.players.core(ME).unwrap().clone();
    for (i, (item, n)) in [(12, ("dirt", 3)), (15, ("cobble", 2)), (20, ("dirt", 4))] {
        core.active_mut().inv.set(i, Some(w.stack(item, n)));
    }
    w.players.insert(ME, core.clone(), 0);
    let lock = w.request(ME, inv_op(6, 12));
    let out = w.exec(&lock).unwrap();
    assert!(out.ledger.0.is_empty());
    assert_eq!(w.players.core(ME).unwrap().active().locked, vec![12]);
    // 期望值：在同一份背包上用界面用的整理函数算。
    let mut want = w.players.core(ME).unwrap().active().clone();
    want.sort_main(&w.reg);
    let before = w.count_in_inv(ME, "dirt") + w.count_in_inv(ME, "cobble");
    let sort = w.request(ME, inv_op(5, 0));
    w.exec(&sort).unwrap();
    assert_eq!(w.players.core(ME).unwrap().active().inv, want.inv);
    assert_eq!(
        w.count_in_inv(ME, "dirt") + w.count_in_inv(ME, "cobble"),
        before
    );
    assert_eq!(
        w.players.core(ME).unwrap().active().inv.get(12),
        Some(w.stack("dirt", 3)),
        "锁定的格不动"
    );
    let off = w.request(ME, inv_op(6, 12));
    w.exec(&off).unwrap();
    assert!(w.players.core(ME).unwrap().active().locked.is_empty());
    let bad = w.request(ME, inv_op(6, 900));
    assert!(w.exec(&bad).is_err());
}
