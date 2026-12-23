//! 窗口翻译层的测试。

use super::*;
use mw_play::FROM_CURSOR;
use mw_ui::slot_ops::{KIND_OTHER, KIND_PALETTE, KIND_SWAP};

fn op(region: Region, kind: u8, slot: u16, button: u8, count: u32) -> SlotOp {
    SlotOp {
        region,
        kind,
        slot,
        slot2: 0,
        button,
        count,
    }
}

const POS: [i32; 3] = [4, 70, -2];

#[test]
fn player_clicks_drags_and_quick_moves_become_inv_actions() {
    let mut drag = op(Region::Player, KIND_DRAG, 2, 1, 0);
    drag.slot2 = 6;
    let ops = [
        op(Region::Player, KIND_CLICK, 3, 1, 0),
        drag,
        op(Region::Player, KIND_QUICK, 4, 0, 9),
    ];
    let got = translate(&ops, Window::Inventory).unwrap();
    assert_eq!(
        got,
        [
            Action::Inv(InvOp {
                kind: 0,
                slot: 3,
                slot2: 0,
                button: 1
            }),
            Action::Inv(InvOp {
                kind: 1,
                slot: 2,
                slot2: 6,
                button: 1
            }),
            Action::Inv(InvOp {
                kind: 2,
                slot: 4,
                slot2: 0,
                button: 0
            }),
        ]
    );
}

#[test]
fn chest_slots_become_container_actions() {
    let ops = [
        op(Region::Machine, KIND_CLICK, 5, 0, 0),
        op(Region::Machine, KIND_CLICK, 5, 1, 0),
        op(Region::Machine, KIND_PLACE, 6, 0, 4),
        op(Region::Machine, KIND_QUICK, 7, 0, 12),
        op(Region::Player, KIND_CLICK, 1, 0, 0),
    ];
    let got = translate(&ops, Window::Container(POS)).unwrap();
    let boxed = |kind, slot, count| Action::Container {
        pos: POS,
        op: ContainerOp { kind, slot, count },
    };
    assert_eq!(got[0], boxed(2, 5, 0));
    assert_eq!(got[1], boxed(3, 5, 0));
    assert_eq!(got[2], boxed(4, 6, 4));
    assert_eq!(got[3], boxed(0, 7, 12));
    assert!(matches!(got[4], Action::Inv(_)));
}

#[test]
fn one_untranslatable_operation_makes_the_whole_batch_direct() {
    for bad in [
        op(Region::Grid, KIND_SWAP, 0, 0, 0),
        op(Region::Upgrade, KIND_SWAP, 0, 0, 0),
        op(Region::Player, KIND_SWAP, 1, 0, 0),
        op(Region::Player, KIND_OTHER, 0, 0, 0),
        op(Region::Player, KIND_PLACE, 3, 0, 300),
        op(Region::Result, KIND_CLICK, 0, 0, 0),
    ] {
        let ops = [op(Region::Player, KIND_CLICK, 3, 0, 0), bad];
        assert_eq!(translate(&ops, Window::Inventory), None, "{bad:?}");
    }
    // 熔炉窗口里整格移进去要按各格的角色挑格，箱格双击凑堆也表达不了。
    let quick_in = [op(Region::Player, KIND_QUICK, 3, 0, 5)];
    assert_eq!(translate(&quick_in, Window::Furnace(POS)), None);
    let collect = [op(Region::Machine, KIND_CLICK, 3, 2, 0)];
    assert_eq!(translate(&collect, Window::Container(POS)), None);
    // 箱子窗口的记录放到背包窗口里翻，箱格没有去处。
    let chest_op = [op(Region::Machine, KIND_CLICK, 3, 0, 0)];
    assert_eq!(translate(&chest_op, Window::Inventory), None);
}

#[test]
fn quick_moving_a_slot_into_a_chest_becomes_a_container_action() {
    let ops = [op(Region::Player, KIND_QUICK, 3, 0, 5)];
    let got = translate(&ops, Window::Container(POS)).unwrap();
    assert_eq!(
        got,
        [Action::Container {
            pos: POS,
            op: ContainerOp {
                kind: 5,
                slot: 3,
                count: 5
            }
        }]
    );
    let empty = [op(Region::Player, KIND_QUICK, 3, 0, 0)];
    assert_eq!(translate(&empty, Window::Container(POS)), None);
}

#[test]
fn offhand_and_pack_clicks_become_section_actions() {
    let ops = [
        op(Region::Off, KIND_CLICK, 0, 1, 0),
        op(Region::Pack, KIND_QUICK, 4, 0, 3),
    ];
    let got = translate(&ops, Window::Inventory).unwrap();
    let sec = |slot, slot2, button| {
        Action::Inv(InvOp {
            kind: 4,
            slot,
            slot2,
            button,
        })
    };
    assert_eq!(got, [sec(0, 0, 1), sec(4, 1, 2)]);
}

#[test]
fn sorting_and_locking_become_inventory_actions() {
    let mut lock = op(Region::Player, KIND_LOCK, 12, 0, 0);
    lock.slot = 12;
    let ops = [op(Region::Player, KIND_SORT, 0, 0, 0), lock];
    let act = |kind, slot| {
        Action::Inv(InvOp {
            kind,
            slot,
            slot2: 0,
            button: 0,
        })
    };
    assert_eq!(
        translate(&ops, Window::Inventory).unwrap(),
        [act(5, 0), act(6, 12)]
    );
}

#[test]
fn dropping_the_cursor_outside_the_panel_becomes_a_throw() {
    let ops = [op(Region::Player, KIND_THROW, 0, 0, 3)];
    assert_eq!(
        translate(&ops, Window::Inventory).unwrap(),
        [Action::Throw {
            from: FROM_CURSOR,
            count: 3,
            aim: [0, 0]
        }]
    );
    let none = [op(Region::Player, KIND_THROW, 0, 0, 0)];
    assert_eq!(translate(&none, Window::Inventory), None);
}

#[test]
fn palette_clicks_become_palette_actions() {
    let mut pick = op(Region::Player, KIND_PALETTE, 0x1234, 1, 0);
    pick.slot2 = 2;
    let got = translate(&[pick], Window::Inventory).unwrap();
    assert_eq!(
        got,
        [Action::Palette {
            item: 0x2_1234,
            button: 1
        }]
    );
}

#[test]
fn an_empty_batch_translates_to_nothing() {
    assert_eq!(translate(&[], Window::Inventory), Some(Vec::new()));
}

#[test]
fn grid_clicks_and_taking_the_result_become_actions() {
    let click = translate(&[op(Region::Grid, KIND_CLICK, 4, 1, 0)], Window::Inventory).unwrap();
    assert_eq!(
        click,
        [Action::Inv(InvOp {
            kind: 4,
            slot: 4,
            slot2: 4,
            button: 1
        })]
    );
    let mut take = op(Region::Result, mw_ui::slot_ops::KIND_CRAFT, 0, 1, 0);
    take.slot2 = 3;
    assert_eq!(
        translate(&[take], Window::Inventory).unwrap(),
        [Action::Craft { dim: 3, mode: 1 }]
    );
}

#[test]
fn online_sends_grid_clicks_and_craft_requests_like_single_player() {
    let mut take = op(Region::Result, mw_ui::slot_ops::KIND_CRAFT, 0, 0, 0);
    take.slot2 = 2;
    let ops = [op(Region::Grid, KIND_CLICK, 0, 0, 0), take];
    assert_eq!(
        translate_each(&ops, Window::Inventory),
        [
            Action::Inv(InvOp {
                kind: 4,
                slot: 0,
                slot2: 4,
                button: 0
            }),
            Action::Craft { dim: 2, mode: 0 }
        ]
    );
}

#[test]
fn scattered_drag_placements_become_place_actions() {
    let got = translate(
        &[
            op(Region::Player, KIND_PLACE, 3, 0, 4),
            op(Region::Pack, KIND_PLACE, 1, 0, 2),
        ],
        Window::Inventory,
    )
    .unwrap();
    let place = |slot, slot2, button| {
        Action::Inv(InvOp {
            kind: 8,
            slot,
            slot2,
            button,
        })
    };
    assert_eq!(got, [place(3, 5, 4), place(1, 1, 2)]);
}

#[test]
fn armor_clicks_and_quick_moves_become_section_seven_and_skip_place() {
    let ops = [
        op(Region::Armor, KIND_CLICK, 1, 0, 0),
        op(Region::Armor, KIND_QUICK, 2, 0, 1),
    ];
    let got = translate(&ops, Window::Inventory).unwrap();
    assert_eq!(
        got,
        [
            Action::Inv(InvOp {
                kind: 4,
                slot: 1,
                slot2: 7,
                button: 0,
            }),
            Action::Inv(InvOp {
                kind: 4,
                slot: 2,
                slot2: 7,
                button: 2,
            }),
        ]
    );
    let place = [op(Region::Armor, KIND_PLACE, 0, 0, 1)];
    assert_eq!(translate(&place, Window::Inventory), None);
}
