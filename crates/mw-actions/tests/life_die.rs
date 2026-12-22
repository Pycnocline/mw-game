//! 死亡遗物：每个死亡序号只办一次、背包到遗物箱守恒、放不下的留身、创造不放箱。
mod lifekit;

use lifekit::terrain::{CHEST, CHEST_IRON};
use lifekit::*;
use mw_actions::life::{spec, LifeAction, LifeKind};
use mw_actions::HandoffKind;
use mw_mod_player::Mode;
use mw_runtime::action::{Place, Reject};

fn die(seq: u64) -> LifeAction {
    LifeAction::Die { seq }
}

fn relic_at(out: &[u8]) -> [i32; 3] {
    let at = |i: usize| i32::from_le_bytes(out[2 + 4 * i..6 + 4 * i].try_into().unwrap());
    [at(0), at(1), at(2)]
}

#[test]
fn survival_death_moves_inventory_into_relic_exactly_once() {
    let mut w = World::new();
    w.put_block([5, 5, 5], CHEST_IRON);
    w.join(ME, &[("axe", 1), ("bread", 3), ("stone", 40)]);
    let seq = w.kill(ME);
    assert_eq!(seq, 1);
    let (stone, bread, axe) = (w.total("stone"), w.total("bread"), w.total("axe"));

    let req = w.request(ME, die(seq));
    let out = w.exec(&req).unwrap();
    assert_eq!(out.handoff, Some(HandoffKind::Relic));
    assert_eq!(out.output[..2], [13, 2]);
    let pos = relic_at(&out.output);
    // 箱子在玩家身边的空格，不在玩家占的两格里。
    assert_eq!(pos, [-1, 64, -1]);
    assert_eq!(w.terrain.blocks[&pos], CHEST_IRON);
    assert!(w.chests.get(pos).is_some());

    // 背包搬空，三种物品总量不变，全部在箱里。
    for item in ["stone", "bread", "axe"] {
        assert_eq!(w.count_in_inv(ME, item), 0);
    }
    assert_eq!(
        (w.total("stone"), w.total("bread"), w.total("axe")),
        (stone, bread, axe)
    );
    let chest = w.chests.get(pos).unwrap();
    assert_eq!(chest.total(), 40 + 3 + 1);

    // 账：背包 −、容器 +，没有铸造与销毁行，白名单为空也守恒。
    assert!(out
        .ledger
        .check_conservation(spec(LifeKind::Die).allowed)
        .is_ok());
    assert!(out
        .ledger
        .0
        .iter()
        .all(|(_, p, _)| matches!(p, Place::Inventory(_) | Place::Container(_))));
    let net = |pl: fn(&Place) -> bool| -> i64 {
        out.ledger
            .0
            .iter()
            .filter(|(_, p, _)| pl(p))
            .map(|(_, _, d)| *d)
            .sum()
    };
    assert_eq!(net(|p| matches!(p, Place::Inventory(_))), -44);
    assert_eq!(net(|p| matches!(p, Place::Container(_))), 44);

    // 同一序号再来一次：空操作，什么都不变。
    let before = w.digest();
    let again = w.request(ME, die(seq));
    let out = w.exec(&again).unwrap();
    assert_eq!(out.output[..2], [13, 0]);
    assert_eq!(out.handoff, None);
    assert!(out.ledger.0.is_empty() && out.touched.is_empty());
    assert_eq!(w.digest(), before);
    assert_eq!(w.chests.len(), 1);
}

#[test]
fn repeat_is_still_a_noop_after_respawn_and_future_seq_is_rejected() {
    let mut w = World::new();
    w.join(ME, &[("stone", 5)]);
    let seq = w.kill(ME);
    let before = w.digest();
    let early = w.request(ME, die(seq + 1));
    assert!(matches!(w.exec(&early), Err(Reject::Invalid(_))));
    assert_eq!(w.digest(), before);

    let req = w.request(ME, die(seq));
    w.exec(&req).unwrap();
    // 重生后（上一次已办），再来同一序号：空操作，箱子不会重复。
    let respawn = mw_mod_vitals::Intent {
        player: ME,
        expect_rev: None,
        op: mw_mod_vitals::Op::Respawn,
    };
    let checked =
        <mw_mod_vitals::VitalsDomain as mw_runtime::action::Domain>::check(&w.vitals, &respawn)
            .unwrap();
    let mut st = mw_mod_vitals::VitalsStage::default();
    <mw_mod_vitals::VitalsDomain as mw_runtime::action::Domain>::apply(
        &w.vitals,
        &mut st,
        &checked.plan,
    )
    .unwrap();
    mw_mod_vitals::commit(&mut w.vitals, st, 0);
    let stale = w.request(ME, die(seq));
    let out = w.exec(&stale).unwrap();
    assert_eq!(out.output[..2], [13, 0]);
    assert_eq!(w.chests.len(), 1);
}

#[test]
fn overflow_stays_on_the_player_and_ledger_matches_what_moved() {
    let mut w = World::new();
    // 没有铁箱，退回 27 格的普通箱：36 把不可堆叠的斧，9 把留在身上。
    w.terrain.no_iron = true;
    w.fill(ME, 0, "axe", 1);
    let seq = w.kill(ME);
    let req = w.request(ME, die(seq));
    let out = w.exec(&req).unwrap();
    assert_eq!(w.count_in_inv(ME, "axe"), 9);
    let pos = relic_at(&out.output);
    assert_eq!(w.chests.get(pos).unwrap().total(), 27);
    assert_eq!(w.total("axe"), 36);
    let moved: i64 = out
        .ledger
        .0
        .iter()
        .filter(|(_, p, _)| matches!(p, Place::Container(_)))
        .map(|(_, _, d)| *d)
        .sum();
    assert_eq!(moved, 27);
    // 回执里的移入总件数与箱内一致。
    assert_eq!(out.output[14..], 27u32.to_le_bytes());
}

#[test]
fn the_iron_relic_chest_has_fifty_four_slots_so_the_same_bag_fits_whole() {
    let mut w = World::new();
    w.fill(ME, 0, "axe", 1);
    let seq = w.kill(ME);
    let req = w.request(ME, die(seq));
    let out = w.exec(&req).unwrap();
    let pos = relic_at(&out.output);
    assert_eq!(w.terrain.blocks[&pos], CHEST_IRON);
    assert_eq!(
        w.count_in_inv(ME, "axe"),
        0,
        "36 把不可堆叠的斧，54 格装得下"
    );
    assert_eq!(w.chests.get(pos).unwrap().total(), 36);
    assert_eq!(w.chests.get(pos).unwrap().slots().len(), 54);
}

#[test]
fn creative_death_places_no_relic_and_keeps_inventory() {
    let mut w = World::new();
    w.join(ME, &[("stone", 10)]);
    w.set_mode(ME, Mode::Creative);
    let seq = w.kill(ME);
    let req = w.request(ME, die(seq));
    let out = w.exec(&req).unwrap();
    assert_eq!(out.output[..2], [13, 1]);
    assert_eq!(out.handoff, None);
    assert!(w.terrain.blocks.is_empty() && w.chests.is_empty());
    assert!(out.ledger.0.is_empty());
    // 标记已写：再来是空操作。
    let again = w.request(ME, die(seq));
    assert_eq!(w.exec(&again).unwrap().output[..2], [13, 0]);
    assert!(w.vitals.rec(ME).unwrap().relic_done);
}

#[test]
fn falls_back_to_plain_chest_and_empty_inventory_places_nothing() {
    let mut w = World::new();
    w.terrain.no_iron = true;
    w.join(ME, &[("stone", 2)]);
    let seq = w.kill(ME);
    let req = w.request(ME, die(seq));
    let out = w.exec(&req).unwrap();
    assert_eq!(w.terrain.blocks[&relic_at(&out.output)], CHEST);

    let mut w = World::new();
    let seq = w.kill(ME);
    let req = w.request(ME, die(seq));
    let out = w.exec(&req).unwrap();
    assert_eq!(out.output[..2], [13, 1]);
    assert_eq!(out.handoff, None);
    assert!(w.chests.is_empty());
}

#[test]
fn same_inputs_give_identical_stages_and_failures_change_nothing() {
    let run = || {
        let mut w = World::new();
        w.put_block([5, 5, 5], CHEST_IRON);
        w.join(ME, &[("axe", 1), ("stone", 70)]);
        let seq = w.kill(ME);
        let req = w.request(ME, die(seq));
        let out = w.exec(&req).unwrap();
        (format!("{:?}", out.stages), out.output, w.digest())
    };
    assert_eq!(run(), run());

    // 活着的玩家不能办遗物。
    let mut w = World::new();
    let before = w.digest();
    let req = w.request(ME, die(1));
    assert!(matches!(w.exec(&req), Err(Reject::Invalid(_))));
    assert_eq!(w.digest(), before);
}

#[test]
fn what_is_on_the_cursor_and_in_the_crafting_grid_goes_into_the_relic_too() {
    let mut w = World::new();
    w.put_block([5, 5, 5], CHEST_IRON);
    w.join(ME, &[("stone", 4)]);
    let mut core = w.players.core(ME).unwrap().clone();
    core.survival.cursor.0 = Some(w.stack("axe", 1));
    core.survival.grid.set(0, Some(w.stack("bread", 2)));
    w.players.insert(ME, core, 0);
    let seq = w.kill(ME);

    let req = w.request(ME, die(seq));
    let out = w.exec(&req).unwrap();
    let chest = w.chests.get(relic_at(&out.output)).unwrap();
    assert_eq!(chest.total(), 4 + 1 + 2);
    let inv = w.players.core(ME).unwrap().active();
    assert!(inv.cursor.0.is_none());
    assert!(inv.grid.slots().iter().all(Option::is_none));
    assert!(out
        .ledger
        .check_conservation(spec(LifeKind::Die).allowed)
        .is_ok());
}
