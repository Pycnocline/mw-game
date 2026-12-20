//! 按操作表驱动假域：守恒、白名单、冲突、过期修订、确定性顺序。
mod fake;

use fake::*;
use mw_actions::table::{CONTAINERS, DROPS, PLAYER, TERRAIN};
use mw_actions::{merge, run, spec, Action, OpKind, Part};
use mw_runtime::action::{Ledger, Pin, Place, Reason, Reject};

fn dig() -> Action {
    Action::Break {
        pos: [1, 2, 3],
        face: 0,
    }
}

#[test]
fn break_conserves_and_applies_in_table_order() {
    let out = run(&Fake, &View::new(), &request(dig())).unwrap();
    assert_eq!(out.stages.order, [CONTAINERS, TERRAIN, PLAYER, DROPS]);
    assert_eq!(out.stages.terrain.0, b"T");
    assert!(out.ledger.totals().values().all(|&s| s == 0));
    assert_eq!(out.touched, vec![player(7), block([1, 2, 3])]);
    assert_eq!(out.pins.len(), 2);
    assert!(out.pins.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn same_input_same_outcome() {
    let (v, r) = (View::new(), request(dig()));
    assert_eq!(run(&Fake, &v, &r).unwrap(), run(&Fake, &v, &r).unwrap());
}

#[test]
fn unbalanced_ledger_is_rejected_before_apply() {
    let mut v = View::new();
    v.give = 2;
    assert_eq!(
        run(&Fake, &v, &request(dig())),
        Err(Reject::Invalid("账本合计不为零"))
    );
}

#[test]
fn mint_reason_outside_whitelist_is_rejected() {
    let mut v = View::new();
    v.reason = Some(Reason::Spawn);
    assert!(matches!(
        run(&Fake, &v, &request(dig())),
        Err(Reject::Invalid(_))
    ));
    // 放置只允许 Consume；Inv 没有白名单，连 BlockDrop 也不行。
    v.reason = Some(Reason::BlockDrop);
    let use_block = Action::UseBlock {
        pos: [0; 3],
        face: 1,
        hand: 0,
        look: mw_actions::LOOK_NONE,
    };
    assert!(matches!(
        run(&Fake, &v, &request(use_block)),
        Err(Reject::Invalid(_))
    ));
    assert_eq!(spec(OpKind::Inv).allowed, &[]);
    assert_eq!(
        spec(OpKind::Break).allowed,
        &[Reason::BlockDrop, Reason::ToolWear]
    );
    assert_eq!(spec(OpKind::UseBlock).allowed, &[Reason::Consume]);
}

#[test]
fn cross_domain_write_to_same_scope_conflicts() {
    let mut v = View::new();
    v.player_writes_block = true;
    assert_eq!(run(&Fake, &v, &request(dig())), Err(Reject::Conflict));
}

#[test]
fn stale_expect_pin_is_rejected() {
    let mut v = View::new();
    v.revs.insert(block([1, 2, 3]), 5);
    let mut r = request(dig());
    r.expect = vec![Pin {
        scope: block([1, 2, 3]),
        rev: 4,
    }];
    assert_eq!(
        run(&Fake, &v, &r),
        Err(Reject::Stale {
            scope: block([1, 2, 3]),
            expected: 4,
            actual: 5
        })
    );
    r.expect = vec![Pin {
        scope: block([1, 2, 3]),
        rev: 5,
    }];
    assert!(run(&Fake, &v, &r).is_ok());
}

#[test]
fn stale_read_pin_from_a_part_is_rejected() {
    let mut v = View::new();
    v.revs.insert(player(7), 3);
    let part = Part {
        domain: PLAYER,
        reads: vec![Pin {
            scope: player(7),
            rev: 2,
        }],
        writes: vec![],
        ledger: Ledger::default(),
    };
    let err = merge(spec(OpKind::Inv), vec![part], &[], &v).unwrap_err();
    assert!(matches!(
        err,
        Reject::Stale {
            expected: 2,
            actual: 3,
            ..
        }
    ));
}

#[test]
fn same_domain_may_repeat_a_scope_and_part_order_does_not_matter() {
    let v = View::new();
    let mk = |d, s| Part {
        domain: d,
        reads: vec![],
        writes: vec![Pin { scope: s, rev: 0 }],
        ledger: Ledger::default(),
    };
    let a = vec![
        mk(PLAYER, player(1)),
        mk(PLAYER, player(1)),
        mk(TERRAIN, block([0; 3])),
    ];
    let mut b = a.clone();
    b.reverse();
    let spec = spec(OpKind::Break);
    assert_eq!(
        merge(spec, a, &[], &v).unwrap(),
        merge(spec, b, &[], &v).unwrap()
    );
}

#[test]
fn stock_and_room_limits_are_enforced() {
    let mut v = View::new();
    let row = |place, d| {
        let mut l = Ledger::default();
        l.push(stone(), place, d);
        l.push(stone(), Place::Ground(0), -d);
        Part {
            domain: PLAYER,
            reads: vec![],
            writes: vec![],
            ledger: l,
        }
    };
    v.stock.insert((Place::Inventory(1), stone()), 1);
    let inv = spec(OpKind::Inv);
    assert!(merge(inv, vec![row(Place::Inventory(1), -1)], &[], &v).is_ok());
    assert!(merge(inv, vec![row(Place::Inventory(1), -2)], &[], &v).is_err());
    v.room = Some(2);
    assert!(merge(inv, vec![row(Place::Inventory(1), 2)], &[], &v).is_ok());
    let err = merge(inv, vec![row(Place::Inventory(1), 5)], &[], &v).unwrap_err();
    assert!(matches!(err, Reject::NoSpace { short: 3, .. }));
}

#[test]
fn every_op_checks_and_applies_the_same_domains() {
    for kind in [
        OpKind::Break,
        OpKind::UseBlock,
        OpKind::Pickup,
        OpKind::Inv,
        OpKind::Container,
    ] {
        let s = spec(kind);
        let (mut c, mut a) = (s.check.to_vec(), s.apply.to_vec());
        c.sort();
        a.sort();
        assert_eq!(c, a, "{kind:?}");
        c.dedup();
        assert_eq!(c.len(), s.check.len(), "{kind:?} 域重复");
    }
}
