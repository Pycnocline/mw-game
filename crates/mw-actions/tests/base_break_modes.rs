//! 挖掘的两种特殊模式：只拆除（不掉落、不核对工具）与掉到地上，以及未知模式被拒。
mod basekit;

use basekit::terrain::{DIRT, STONE};
use basekit::*;
use mw_actions::{spec, Action, OpKind};
use mw_runtime::action::{Place, Reason};

fn dig(pos: [i32; 3]) -> Action {
    Action::Break { pos, face: 5 }
}

/// 行为变更（#2658）：徒手挖石头现在与 `BREAK_NO_DROP` 一样允许破坏且不产出掉落。
#[test]
fn removal_only_mode_skips_drops_and_the_tool_gate() {
    let mut w = World::new();
    w.put_block(AHEAD, STONE);
    let normal = w.request(ME, dig(AHEAD));
    let normal_out = w.check(&normal).unwrap();
    assert!(normal_out
        .ledger
        .0
        .iter()
        .all(|(_, p, _)| !matches!(p, Place::Mint(Reason::BlockDrop | Reason::Spawn))));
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

/// 客户端传 `BREAK_TO_GROUND` 不得绕过工具门槛在地面生成掉落。
#[test]
fn ground_mode_cannot_bypass_wrong_tool_drop_gate() {
    for held in [None, Some("pick_wood"), Some("axe")] {
        let mut w = World::new();
        w.join(ME, &held.map(|h| (h, 1)).into_iter().collect::<Vec<_>>());
        w.put_block(AHEAD, STONE);
        let req = w.request(
            ME,
            Action::Break {
                pos: AHEAD,
                face: mw_actions::BREAK_TO_GROUND,
            },
        );
        let out = w.exec(&req).unwrap();
        assert!(!w.terrain.blocks.contains_key(&AHEAD), "{held:?}");
        assert_eq!(w.total("cobble"), 0, "{held:?}");
        assert!(out
            .ledger
            .0
            .iter()
            .all(|(_, p, _)| !matches!(p, Place::Mint(Reason::BlockDrop | Reason::Spawn))));
    }
}

/// 显式无掉落方块即使存在同名掉落条目，最高级工具与地面掉落模式也不得产出。
#[test]
fn explicit_no_drop_block_yields_nothing_even_with_top_tool() {
    let mut w = World::new();
    w.join(ME, &[("pick_stone", 1)]);
    w.put_block(AHEAD, basekit::terrain::SNOW_LAYER);
    for face in [5, mw_actions::BREAK_TO_GROUND] {
        w.put_block(AHEAD, basekit::terrain::SNOW_LAYER);
        let req = w.request(ME, Action::Break { pos: AHEAD, face });
        let out = w.exec(&req).unwrap();
        assert!(!w.terrain.blocks.contains_key(&AHEAD));
        assert_eq!(w.total("snow_layer"), 0);
        assert!(out
            .ledger
            .0
            .iter()
            .all(|(_, p, _)| !matches!(p, Place::Mint(Reason::BlockDrop | Reason::Spawn))));
    }
}

#[test]
fn ground_mode_spills_the_drop_on_the_ground_even_when_the_bag_is_full() {
    for face in [5, mw_actions::BREAK_TO_GROUND] {
        let mut w = World::new();
        w.put_block(AHEAD, DIRT);
        let mut core = w.players.core(ME).unwrap().clone();
        let full = w.stack("stone", 64);
        for i in 0..core.active().inv.len() {
            core.active_mut().inv.set(i, Some(full));
        }
        w.players.insert(ME, core, 0);
        let req = w.request(ME, Action::Break { pos: AHEAD, face });
        let out = w.exec(&req).unwrap();
        assert!(!w.terrain.blocks.contains_key(&AHEAD), "face={face}");
        assert_eq!(w.count_in_inv(ME, "dirt"), 0, "face={face}");
        assert_eq!(w.total("dirt"), 1, "掉在地上的一份 face={face}");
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
