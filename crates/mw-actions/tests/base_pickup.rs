//! 拾取：距离、整堆入包、背包放不下整条拒绝、同刻两人抢同一堆。
mod basekit;

use basekit::*;
use mw_actions::{spec, Action, HandoffKind, OpKind};
use mw_mod_drops::DropsRead;
use mw_runtime::action::{Pin, Place, Reject, Scope, ScopeKey};

const NEAR: [f32; 3] = [0.5, 64.5, 1.5];

fn grab(id: u64) -> Action {
    Action::Pickup { drop_id: id }
}

#[test]
fn nearby_pile_moves_into_inventory_without_minting() {
    let mut w = World::new();
    let id = w.put_drop(NEAR, "cobble", 10);
    let req = w.request(ME, grab(id));
    let out = w.exec(&req).unwrap();
    assert_eq!(out.handoff, Some(HandoffKind::Pickup));
    assert_eq!(w.count_in_inv(ME, "cobble"), 10);
    assert!(w.drops.get(id).is_none());
    assert!(out
        .ledger
        .0
        .iter()
        .all(|(_, p, _)| !matches!(p, Place::Mint(_) | Place::Burn(_))));
    assert!(out
        .ledger
        .check_conservation(spec(OpKind::Pickup).allowed)
        .is_ok());
    assert_eq!(w.total("cobble"), 10);
}

#[test]
fn far_pile_is_rejected_without_change() {
    let mut w = World::new();
    let id = w.put_drop([0.5, 64.5, 9.5], "cobble", 4);
    let before = w.digest();
    let req = w.request(ME, grab(id));
    assert_eq!(w.exec(&req).unwrap_err(), Reject::OutOfReach);
    assert_eq!(w.digest(), before);
}

#[test]
fn unknown_pile_and_full_inventory_are_rejected_whole() {
    let mut w = World::new();
    let missing = w.request(ME, grab(999));
    assert_eq!(w.exec(&missing).unwrap_err(), Reject::Missing);
    w.fill_inventory(ME, 0, 0);
    let id = w.put_drop(NEAR, "cobble", 10);
    let before = w.digest();
    let req = w.request(ME, grab(id));
    assert!(matches!(w.exec(&req), Err(Reject::NoSpace { .. })));
    assert_eq!(w.digest(), before);
    assert_eq!(w.drops.get(id).unwrap().count, 10);
}

#[test]
fn two_players_racing_for_one_pile_only_one_is_credited() {
    let mut w = World::new();
    w.join(OTHER, &[]);
    let id = w.put_drop(NEAR, "cobble", 10);
    // 两人各自在同一状态下发请求，按到达序依次核对、提交。
    let first = w.request(ME, grab(id));
    let second = w.request(OTHER, grab(id));
    assert!(w.check(&second).is_ok(), "提交前两人都能拿");
    w.exec(&first).unwrap();
    assert_eq!(w.exec(&second).unwrap_err(), Reject::Missing);
    assert_eq!(w.count_in_inv(ME, "cobble"), 10);
    assert_eq!(w.count_in_inv(OTHER, "cobble"), 0);
    assert_eq!(w.total("cobble"), 10);
}

#[test]
fn racing_request_with_old_pile_revision_reads_stale() {
    let mut w = World::new();
    w.join(OTHER, &[]);
    let id = w.put_drop(NEAR, "cobble", 10);
    let other_id = w.put_drop([0.5, 64.5, 1.0], "dirt", 2);
    let seen = Pin {
        scope: Scope {
            domain: "base:drops",
            key: ScopeKey::Whole,
        },
        rev: w.drops.rev(),
    };
    let first = w.request(ME, grab(id));
    w.exec(&first).unwrap();
    // 另一堆还在，但域修订已被第一次拾取推进，带旧修订的请求被拒。
    let mut second = w.request(OTHER, grab(other_id));
    second.expect = vec![seen];
    assert!(matches!(w.exec(&second), Err(Reject::Stale { .. })));
    // 不带预期则读到最新状态，照常成功。
    second.expect.clear();
    w.exec(&second).unwrap();
    assert_eq!(w.count_in_inv(OTHER, "dirt"), 2);
}
