//! 挖掘的两种特殊模式：只拆除（不掉落、不核对工具）与掉到地上，以及未知模式被拒。
mod basekit;

use basekit::terrain::{DIRT, STONE};
use basekit::*;
use mw_actions::{spec, Action, OpKind};
use mw_runtime::action::{Place, Reason};

fn dig(pos: [i32; 3]) -> Action {
    Action::Break { pos, face: 5 }
}

#[test]
fn removal_only_mode_skips_drops_and_the_tool_gate() {
    let mut w = World::new();
    w.put_block(AHEAD, STONE);
    // 徒手挖石头本来要被拒绝；只拆除的模式不核对采集工具，也不产出掉落。
    let normal = w.request(ME, dig(AHEAD));
    assert!(w.check(&normal).is_err());
    let req = w.request(
        ME,
        Action::Break {
            pos: AHEAD,
            face: mw_actions::BREAK_NO_DROP,
        },
    );
    let out = w.exec(&req).unwrap();
    assert!(!w.terrain.blocks.contains_key(&AHEAD));
    assert_eq!(w.total("cobble"), 0);
    assert!(out
        .ledger
        .0
        .iter()
        .all(|(_, p, _)| !matches!(p, Place::Mint(_))));
}

#[test]
fn ground_mode_spills_the_drop_on_the_ground_even_when_the_bag_is_full() {
    let mut w = World::new();
    w.put_block(AHEAD, DIRT);
    let mut core = w.players.core(ME).unwrap().clone();
    let full = w.stack("stone", 64);
    for i in 0..core.active().inv.len() {
        core.active_mut().inv.set(i, Some(full));
    }
    w.players.insert(ME, core, 0);
    let normal = w.request(ME, dig(AHEAD));
    assert!(w.check(&normal).is_err(), "背包放不下");
    let req = w.request(
        ME,
        Action::Break {
            pos: AHEAD,
            face: mw_actions::BREAK_TO_GROUND,
        },
    );
    let out = w.exec(&req).unwrap();
    assert!(!w.terrain.blocks.contains_key(&AHEAD));
    assert_eq!(w.count_in_inv(ME, "dirt"), 0);
    assert_eq!(w.total("dirt"), 1, "掉在地上的一份");
    let mints: Vec<_> = out
        .ledger
        .0
        .iter()
        .filter(|(_, p, _)| matches!(p, Place::Mint(_)))
        .collect();
    assert_eq!(mints.len(), 1);
    assert_eq!(mints[0].1, Place::Mint(Reason::BlockDrop));
    assert!(out
        .ledger
        .check_conservation(spec(OpKind::Break).allowed)
        .is_ok());
}

#[test]
fn unknown_break_modes_are_refused() {
    let mut w = World::new();
    w.put_block(AHEAD, DIRT);
    let req = w.request(
        ME,
        Action::Break {
            pos: AHEAD,
            face: 8,
        },
    );
    assert!(w.check(&req).is_err());
}
