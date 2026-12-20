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
