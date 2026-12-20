//! 背包点选与箱包互转：语义、拒绝不留痕、交接类别。
mod basekit;

use basekit::terrain::CHEST;
use basekit::*;
use mw_actions::{spec, Action, ContainerOp, HandoffKind, InvOp, OpKind};
use mw_runtime::action::Reject;

const BOX: [i32; 3] = AHEAD;

fn inv(kind: u8, slot: u16, slot2: u16, button: u8) -> Action {
    Action::Inv(InvOp {
        kind,
        slot,
        slot2,
        button,
    })
}

fn boxed(kind: u8, slot: u16, count: u32) -> Action {
    Action::Container {
        pos: BOX,
        op: ContainerOp { kind, slot, count },
    }
}

fn world_with_chest() -> World {
    let mut w = World::new();
    w.join(ME, &[("dirt", 4)]);
    w.put_block(BOX, CHEST);
    w.put_chest(BOX, &[("cobble", 5)]);
    w
}

#[test]
fn select_changes_only_the_player() {
    let mut w = World::new();
    let req = w.request(ME, inv(3, 4, 0, 0));
    let out = w.exec(&req).unwrap();
    assert_eq!(w.players.core(ME).unwrap().active().selected, 4);
    assert_eq!(out.touched.len(), 1);
    assert!(out.ledger.0.is_empty());
    assert_eq!(out.handoff, None);
}

#[test]
fn bad_inventory_operations_are_rejected() {
    let mut w = World::new();
    let before = w.digest();
    for action in [
        inv(9, 0, 0, 0),
        inv(0, 500, 0, 0),
        inv(3, 20, 0, 0),
        inv(1, 3, 1, 0),
    ] {
        let req = w.request(ME, action);
        assert!(
            matches!(w.exec(&req), Err(Reject::Invalid(_))),
            "{action:?}"
        );
    }
    assert_eq!(w.digest(), before);
}

#[test]
fn taking_from_a_chest_moves_items_and_hands_off() {
    let mut w = world_with_chest();
    let req = w.request(ME, boxed(0, 0, 3));
    let out = w.exec(&req).unwrap();
    assert_eq!(out.handoff, Some(HandoffKind::ContainerTransfer));
    assert_eq!(w.count_in_inv(ME, "cobble"), 3);
    assert_eq!(w.chests.get(BOX).unwrap().total(), 2);
    assert_eq!(w.total("cobble"), 5);
    assert!(out
        .ledger
        .check_conservation(spec(OpKind::Container).allowed)
        .is_ok());
}

#[test]
fn putting_into_a_chest_takes_the_held_item() {
    let mut w = world_with_chest();
    let req = w.request(ME, boxed(1, 1, 3));
    let out = w.exec(&req).unwrap();
    assert_eq!(w.count_in_inv(ME, "dirt"), 1);
    assert_eq!(w.chests.get(BOX).unwrap().total(), 8);
    assert_eq!(w.total("dirt"), 4);
    assert!(out
        .ledger
        .check_conservation(spec(OpKind::Container).allowed)
        .is_ok());
}

#[test]
fn bad_transfers_are_rejected_without_change() {
    let mut w = world_with_chest();
    let before = w.digest();
    for action in [
        boxed(0, 5, 1),  // 空槽
        boxed(0, 0, 6),  // 超过槽内数量
        boxed(1, 1, 9),  // 超过手持数量
        boxed(9, 0, 1),  // 未知方式
        boxed(0, 99, 1), // 槽位越界
    ] {
        let req = w.request(ME, action);
        assert!(w.exec(&req).is_err(), "{action:?}");
    }
    let mut far = world_with_chest();
    far.put_block([0, 65, 30], CHEST);
    let req = far.request(
        ME,
        Action::Container {
            pos: [0, 65, 30],
            op: ContainerOp {
                kind: 0,
                slot: 0,
                count: 1,
            },
        },
    );
    assert_eq!(far.exec(&req).unwrap_err(), Reject::OutOfReach);
    assert_eq!(w.digest(), before);
}

#[test]
fn taking_with_a_full_inventory_leaves_the_chest_alone() {
    let mut w = world_with_chest();
    w.fill_inventory(ME, 0, 0);
    let before = w.digest();
    let req = w.request(ME, boxed(0, 0, 3));
    assert!(matches!(w.exec(&req), Err(Reject::NoSpace { .. })));
    assert_eq!(w.digest(), before);
}
