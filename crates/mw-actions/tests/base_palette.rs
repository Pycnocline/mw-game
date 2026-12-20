//! 创造物品栏取物：只有创造模式能用，规则与界面一致，账记成生成与消耗。
mod basekit;

use basekit::*;
use mw_actions::{spec, Action, OpKind};

fn palette(item: &str, w: &World, button: u8) -> Action {
    Action::Palette {
        item: w.reg.id(item).map_or(0, |i| i.0),
        button,
    }
}

fn creative() -> World {
    let mut w = World::new();
    w.go_creative(ME, &[]);
    w
}

#[test]
fn left_click_takes_a_full_stack_then_clears_the_cursor() {
    let mut w = creative();
    let req = w.request(ME, palette("dirt", &w, 0));
    let out = w.exec(&req).unwrap();
    assert_eq!(w.cursor(ME), Some(("dirt".into(), 64)));
    assert!(out
        .ledger
        .check_conservation(spec(OpKind::Palette).allowed)
        .is_ok());
    let req = w.request(ME, palette("cobble", &w, 0));
    w.exec(&req).unwrap();
    assert_eq!(w.cursor(ME), None, "光标上有东西时左键清掉");
}

#[test]
fn right_click_adds_one_at_a_time_and_middle_replaces_with_a_full_stack() {
    let mut w = creative();
    for want in [1, 2, 3] {
        let req = w.request(ME, palette("dirt", &w, 1));
        w.exec(&req).unwrap();
        assert_eq!(w.cursor(ME), Some(("dirt".into(), want)));
    }
    let req = w.request(ME, palette("cobble", &w, 1));
    w.exec(&req).unwrap();
    assert_eq!(w.cursor(ME), Some(("cobble".into(), 1)), "换了物品从一件起");
    let req = w.request(ME, palette("dirt", &w, 4));
    let out = w.exec(&req).unwrap();
    assert_eq!(w.cursor(ME), Some(("dirt".into(), 64)));
    assert!(out
        .ledger
        .check_conservation(spec(OpKind::Palette).allowed)
        .is_ok());
}

#[test]
fn shift_click_fills_the_bag_and_the_trash_clears_the_cursor() {
    let mut w = creative();
    let req = w.request(ME, palette("stone", &w, 2));
    w.exec(&req).unwrap();
    assert_eq!(w.count_in_inv(ME, "stone"), 64);
    w.set_cursor(ME, "dirt", 9);
    let req = w.request(ME, palette("", &w, 3));
    w.exec(&req).unwrap();
    assert_eq!(w.cursor(ME), None);
}

#[test]
fn survival_players_and_bad_item_numbers_are_refused_without_a_trace() {
    let mut w = World::new();
    w.join(ME, &[("dirt", 1)]);
    let before = w.digest();
    let req = w.request(ME, palette("dirt", &w, 0));
    assert!(w.exec(&req).is_err(), "生存模式不能凭空取物");
    assert_eq!(w.digest(), before);
    let mut c = creative();
    let before = c.digest();
    let bad = Action::Palette {
        item: 1 << 20,
        button: 0,
    };
    let req = c.request(ME, bad);
    assert!(c.exec(&req).is_err());
    let req = c.request(ME, palette("dirt", &c, 9));
    assert!(c.exec(&req).is_err());
    assert_eq!(c.digest(), before);
}
