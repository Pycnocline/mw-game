//! 挖掘：触达与视线、工具、掉落只铸一次、箱子清空与背包容量、过期修订。
mod basekit;

use basekit::terrain::{BEDROCK, CHEST, DIRT, STONE};
use basekit::*;
use mw_actions::{spec, Action, HandoffKind, OpKind};
use mw_mod_drops::DropsRead;
use mw_runtime::action::{Pin, Place, Reason, Reject, Scope, ScopeKey};

fn dig(pos: [i32; 3]) -> Action {
    Action::Break { pos, face: 5 }
}

fn ground_count(w: &World, item: &str) -> i64 {
    w.drops
        .near([0.0; 3], 1.0e6)
        .into_iter()
        .filter(|d| d.key.item == item)
        .map(|d| i64::from(d.count))
        .sum()
}

#[test]
fn drop_is_minted_once_as_block_drop_and_conserves() {
    let mut w = World::new();
    w.put_block(AHEAD, DIRT);
    let req = w.request(ME, dig(AHEAD));
    let out = w.exec(&req).unwrap();
    let mints: Vec<_> = out
        .ledger
        .0
        .iter()
        .filter(|(_, p, _)| matches!(p, Place::Mint(_)))
        .collect();
    assert_eq!(mints.len(), 1, "掉落只铸一次");
    assert_eq!(mints[0].1, Place::Mint(Reason::BlockDrop));
    assert_eq!(mints[0].2, -1);
    assert!(out
        .ledger
        .check_conservation(spec(OpKind::Break).allowed)
        .is_ok());
    assert_eq!(w.count_in_inv(ME, "dirt"), 0, "生存挖掘不直接进背包");
    let piles = w.drops.near([0.0; 3], 1.0e6);
    assert_eq!(piles.len(), 1);
    assert_eq!(piles[0].key.item, "dirt");
    assert_eq!(piles[0].count, 1);
    assert_eq!(piles[0].pos, AHEAD.map(|v| v as f32 + 0.5));
    assert_eq!(piles[0].delay_ms, 400);
    assert!(!w.terrain.blocks.contains_key(&AHEAD));
    assert_eq!(out.handoff, None);
    assert_eq!(w.total("dirt"), net_minted(&out.ledger, "dirt"));
}

#[test]
fn replayed_request_after_commit_does_not_mint_again() {
    let mut w = World::new();
    w.put_block(AHEAD, DIRT);
    let req = w.request(ME, dig(AHEAD));
    w.exec(&req).unwrap();
    // 方块已不在：原请求再次核对被拒，地面仍只有一份。
    assert!(w.check(&req).is_err());
    assert_eq!(w.count_in_inv(ME, "dirt"), 0);
    assert_eq!(ground_count(&w, "dirt"), 1);
}

#[test]
fn matching_tool_wears_and_whitelist_covers_it() {
    let mut w = World::new();
    w.join(ME, &[("pick_stone", 1)]);
    w.put_block(AHEAD, STONE);
    let req = w.request(ME, dig(AHEAD));
    let out = w.exec(&req).unwrap();
    assert!(out
        .ledger
        .0
        .iter()
        .any(|(_, p, _)| *p == Place::Burn(Reason::ToolWear)));
    assert!(out
        .ledger
        .check_conservation(spec(OpKind::Break).allowed)
        .is_ok());
    let held = w.players.core(ME).unwrap().active().held().unwrap();
    assert_eq!(w.reg.tool_durability(held), Some((2, 3)));
    assert_eq!(w.count_in_inv(ME, "cobble"), 0);
    assert_eq!(ground_count(&w, "cobble"), 1);
    assert_eq!(w.total("pick_stone"), 1);
}

#[test]
fn exhausted_tool_disappears() {
    let mut w = World::new();
    w.join(ME, &[("pick_frail", 1)]);
    w.put_block(AHEAD, STONE);
    let req = w.request(ME, dig(AHEAD));
    let out = w.exec(&req).unwrap();
    assert_eq!(net_minted(&out.ledger, "pick_frail"), -1);
    assert_eq!(w.count_in_inv(ME, "pick_frail"), 0);
    assert_eq!(w.count_in_inv(ME, "cobble"), 0);
    assert_eq!(ground_count(&w, "cobble"), 1);
}

/// 行为变更（#2658）：允许破坏的方块在空手、错类别或低档位工具下仍可破坏，但零掉落；
/// 手持工具仍按原规则磨损一点。
#[test]
fn wrong_tool_or_tier_breaks_without_drops() {
    for held in [None, Some("pick_wood"), Some("axe")] {
        let mut w = World::new();
        w.join(ME, &held.map(|h| (h, 1)).into_iter().collect::<Vec<_>>());
        w.put_block(AHEAD, STONE);
        let req = w.request(ME, dig(AHEAD));
        let out = w.exec(&req).unwrap();
        assert!(!w.terrain.blocks.contains_key(&AHEAD), "{held:?}");
        assert_eq!(w.count_in_inv(ME, "cobble"), 0, "{held:?}");
        assert_eq!(w.total("cobble"), 0, "{held:?}");
        assert!(
            out.ledger
                .0
                .iter()
                .all(|(_, p, _)| !matches!(p, Place::Mint(Reason::BlockDrop | Reason::Spawn))),
            "{held:?}: {:?}",
            out.ledger.0
        );
        if let Some(key) = held {
            let tool = w.players.core(ME).unwrap().active().held().unwrap();
            assert_eq!(w.reg.tool_durability(tool), Some((2, 3)), "{key}");
        }
    }
}

#[test]
fn out_of_reach_and_through_wall_are_rejected() {
    let mut w = World::new();
    w.put_block([0, 65, 20], DIRT);
    w.put_block(AHEAD, DIRT);
    w.put_block([0, 65, 1], STONE);
    let before = w.digest();
    let far = w.request(ME, dig([0, 65, 20]));
    assert_eq!(w.exec(&far).unwrap_err(), Reject::OutOfReach);
    let wall = w.request(ME, dig(AHEAD));
    assert_eq!(w.exec(&wall).unwrap_err(), Reject::NoLineOfSight);
    assert_eq!(w.digest(), before);
}

#[test]
fn unbreakable_and_empty_cells_are_rejected() {
    let mut w = World::new();
    w.put_block(AHEAD, BEDROCK);
    let req = w.request(ME, dig(AHEAD));
    assert!(matches!(w.exec(&req), Err(Reject::Invalid(_))));
    let air = w.request(ME, dig([0, 65, 3]));
    assert!(w.exec(&air).is_err());
}

#[test]
fn chest_contents_move_into_inventory_and_hand_off() {
    let mut w = World::new();
    w.put_block(AHEAD, CHEST);
    w.put_chest(AHEAD, &[("cobble", 5), ("dirt", 3)]);
    let req = w.request(ME, dig(AHEAD));
    let out = w.exec(&req).unwrap();
    assert_eq!(out.handoff, Some(HandoffKind::BreakContainer));
    assert!(w.chests.get(AHEAD).is_none());
    assert_eq!(w.count_in_inv(ME, "cobble"), 5);
    assert_eq!(w.count_in_inv(ME, "dirt"), 3);
    assert_eq!(w.count_in_inv(ME, "chest"), 0, "箱子自身掉落落地");
    assert_eq!(ground_count(&w, "chest"), 1);
    // 箱内物品是搬运，只有箱子本身的掉落是铸造。
    assert_eq!(net_minted(&out.ledger, "cobble"), 0);
    assert_eq!(net_minted(&out.ledger, "chest"), 1);
    assert!(out
        .ledger
        .check_conservation(spec(OpKind::Break).allowed)
        .is_ok());
}

#[test]
fn empty_chest_is_removed_without_handoff() {
    let mut w = World::new();
    w.put_block(AHEAD, CHEST);
    w.put_chest(AHEAD, &[]);
    let req = w.request(ME, dig(AHEAD));
    let out = w.exec(&req).unwrap();
    assert_eq!(out.handoff, None);
    assert!(w.chests.get(AHEAD).is_none());
}

#[test]
fn chest_with_no_room_for_contents_is_rejected_whole() {
    let mut w = World::new();
    w.fill_inventory(ME, 0, 0);
    w.put_block(AHEAD, CHEST);
    w.put_chest(AHEAD, &[("cobble", 5)]);
    let before = w.digest();
    let req = w.request(ME, dig(AHEAD));
    assert!(matches!(w.exec(&req), Err(Reject::NoSpace { .. })));
    assert_eq!(w.digest(), before);
    assert!(w.chests.get(AHEAD).is_some());
    assert!(w.terrain.blocks.contains_key(&AHEAD));
}

#[test]
fn stale_expected_pins_are_rejected() {
    let mut w = World::new();
    w.put_block(AHEAD, DIRT);
    w.put_block([0, 65, 3], DIRT);
    let chunk = Scope {
        domain: "base:terrain",
        key: ScopeKey::Chunk([0, 4, 0]),
    };
    let old = Pin {
        scope: chunk,
        rev: 0,
    };
    let first = w.request(ME, dig(AHEAD));
    w.exec(&first).unwrap();
    // 区块已被第一次挖掘推进到 1，带旧预期的请求被拒。
    let mut second = w.request(ME, dig([0, 65, 3]));
    second.expect = vec![old];
    assert!(matches!(
        w.check(&second),
        Err(Reject::Stale {
            expected: 0,
            actual: 1,
            ..
        })
    ));
    second.expect = vec![Pin {
        scope: chunk,
        rev: 1,
    }];
    assert!(w.check(&second).is_ok());
}

#[test]
fn same_input_gives_same_outcome() {
    let mut w = World::new();
    w.put_block(AHEAD, CHEST);
    w.put_chest(AHEAD, &[("cobble", 5)]);
    let req = w.request(ME, dig(AHEAD));
    let a = w.check(&req).unwrap();
    let b = w.check(&req).unwrap();
    assert_eq!(format!("{a:?}"), format!("{b:?}"));
    assert_eq!(a.output, b.output);
}

#[test]
fn creative_break_needs_no_tool_and_drops_nothing() {
    let mut w = World::new();
    w.go_creative(ME, &[("pick_stone", 1)]);
    w.put_block(AHEAD, STONE);
    let req = w.request(ME, dig(AHEAD));
    let out = w.exec(&req).unwrap();
    assert!(!w.terrain.blocks.contains_key(&AHEAD));
    assert!(out.ledger.0.is_empty(), "不磨损、不掉落：账为空");
    assert_eq!(w.count_in_inv(ME, "stone"), 0);
    assert_eq!(w.count_in_inv(ME, "pick_stone"), 1);
}

#[test]
fn creative_break_still_refuses_bedrock_and_keeps_chest_contents() {
    let mut w = World::new();
    w.go_creative(ME, &[]);
    w.put_block(AHEAD, BEDROCK);
    let req = w.request(ME, dig(AHEAD));
    assert!(w.exec(&req).is_err());
    let mut w = World::new();
    w.go_creative(ME, &[]);
    w.put_block(AHEAD, CHEST);
    w.put_chest(AHEAD, &[("dirt", 5)]);
    let req = w.request(ME, dig(AHEAD));
    let out = w.exec(&req).unwrap();
    assert_eq!(out.handoff, Some(HandoffKind::BreakContainer));
    assert_eq!(w.count_in_inv(ME, "dirt"), 5);
}
