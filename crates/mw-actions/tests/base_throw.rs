//! 丢出：手持格与光标上的堆搬到地面，守恒；创造模式多出一份记为生成；坏请求不留痕。
mod basekit;

use basekit::*;
use mw_actions::{encode_aim, spec, Action, OpKind, FROM_CURSOR, FROM_HELD};
use mw_runtime::action::Reason;

fn throw(from: u8, count: u32) -> Action {
    Action::Throw {
        from,
        count,
        aim: encode_aim(0.0, 0.0),
    }
}

#[test]
fn throwing_one_from_the_held_slot_moves_it_to_the_ground() {
    let mut w = World::new();
    w.join(ME, &[("dirt", 5)]);
    let req = w.request(ME, throw(FROM_HELD, 1));
    let out = w.exec(&req).unwrap();
    assert_eq!(w.count_in_inv(ME, "dirt"), 4);
    assert_eq!(w.total("dirt"), 5, "背包、容器与地面合计不变");
    assert!(out
        .ledger
        .check_conservation(spec(OpKind::Throw).allowed)
        .is_ok());
    assert!(
        out.ledger
            .0
            .iter()
            .all(|(_, p, _)| !matches!(p, mw_runtime::action::Place::Mint(_))),
        "生存模式丢出是搬运，不铸造"
    );
}

#[test]
fn throwing_the_whole_stack_and_the_cursor_work() {
    let mut w = World::new();
    w.join(ME, &[("dirt", 5)]);
    let req = w.request(ME, throw(FROM_HELD, 5));
    w.exec(&req).unwrap();
    assert_eq!(w.count_in_inv(ME, "dirt"), 0);
    w.set_cursor(ME, "cobble", 7);
    let req = w.request(ME, throw(FROM_CURSOR, 3));
    w.exec(&req).unwrap();
    assert_eq!(w.cursor(ME), Some(("cobble".into(), 4)));
    let req = w.request(ME, throw(FROM_CURSOR, 4));
    w.exec(&req).unwrap();
    assert_eq!(w.cursor(ME), None);
    assert_eq!(w.total("cobble"), 7);
}

#[test]
fn creative_throwing_keeps_the_stack_and_books_the_extra_as_spawned() {
    let mut w = World::new();
    w.go_creative(ME, &[("dirt", 5)]);
    let req = w.request(ME, throw(FROM_HELD, 2));
    let out = w.exec(&req).unwrap();
    assert_eq!(w.count_in_inv(ME, "dirt"), 5, "创造模式手持格不减少");
    assert!(out
        .ledger
        .check_conservation(spec(OpKind::Throw).allowed)
        .is_ok());
    assert!(spec(OpKind::Throw).allowed.contains(&Reason::Spawn));
}

#[test]
fn bad_throws_are_refused_without_a_trace() {
    let mut w = World::new();
    w.join(ME, &[("dirt", 5)]);
    let before = w.digest();
    for bad in [
        throw(FROM_HELD, 0),
        throw(FROM_HELD, 6),
        throw(FROM_CURSOR, 1),
        throw(7, 1),
        throw(FROM_HELD, 65),
    ] {
        let req = w.request(ME, bad);
        assert!(w.exec(&req).is_err(), "{bad:?}");
    }
    assert_eq!(w.digest(), before);
    let mut empty = World::new();
    empty.join(ME, &[]);
    let req = empty.request(ME, throw(FROM_HELD, 1));
    assert!(empty.exec(&req).is_err(), "手里没东西");
}
