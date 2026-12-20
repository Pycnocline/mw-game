//! 单机丢出：经 `mw-actions` 把手持格或光标上的堆搬到地面，背包与地面合计不变。
mod actions_kit;

use actions_kit::Rig;
use mw_actions::{encode_aim, FROM_CURSOR, FROM_HELD};
use mw_play::{Action, Mode};

fn throw(from: u8, count: u32) -> Action {
    Action::Throw {
        from,
        count,
        aim: encode_aim(0.0, 0.2),
    }
}

fn on_the_ground(rig: &Rig, item: &str) -> u32 {
    let id = rig.items.id(item).unwrap();
    rig.game
        .loose_items()
        .filter(|d| d.item == id.0)
        .map(|d| d.count)
        .sum()
}

#[test]
fn throwing_from_the_held_slot_moves_items_to_the_ground() {
    let mut rig = Rig::new(Mode::Survival);
    rig.inv.inv.set(0, Some(rig.stack("dirt", 10)));
    let res = rig.act(throw(FROM_HELD, 3), Mode::Survival);
    assert!(res.outcome.is_ok(), "{:?}", res.outcome);
    assert_eq!(rig.count("dirt"), 7);
    assert_eq!(on_the_ground(&rig, "dirt"), 3);
}

#[test]
fn throwing_the_cursor_stack_leaves_the_rest_in_hand() {
    let mut rig = Rig::new(Mode::Survival);
    rig.inv.cursor.0 = Some(rig.stack("dirt", 6));
    let res = rig.act(throw(FROM_CURSOR, 2), Mode::Survival);
    assert!(res.outcome.is_ok(), "{:?}", res.outcome);
    assert_eq!(rig.inv.cursor.0.map(|s| s.count), Some(4));
    assert_eq!(on_the_ground(&rig, "dirt"), 2);
}

#[test]
fn a_bad_throw_changes_nothing() {
    let mut rig = Rig::new(Mode::Survival);
    rig.inv.inv.set(0, Some(rig.stack("dirt", 2)));
    let res = rig.act(throw(FROM_HELD, 5), Mode::Survival);
    assert!(res.outcome.is_err());
    assert_eq!(rig.count("dirt"), 2);
    assert_eq!(on_the_ground(&rig, "dirt"), 0);
}
