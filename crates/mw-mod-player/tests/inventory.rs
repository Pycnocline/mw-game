//! 背包点选、拖放、快速移动与 `mw_items` 纯函数一致。

mod common;
use common::*;
use mw_items::transfer::{click_left, click_right, collect_to_cursor, drag, quick_move_within};
use mw_items::{player::HOTBAR, PlayerInv};
use mw_mod_player::{InvKind, Mode, Op, PlayerCore};

fn seeded() -> (mw_mod_player::PlayersState, PlayerInv) {
    let mut st = state_with(&[]);
    let r = st.registry();
    let mut core = PlayerCore::new(pose());
    core.survival.inv.set(0, Some(stack(r, "log", 60)));
    core.survival.inv.set(1, Some(stack(r, "log", 10)));
    core.survival.inv.set(2, Some(stack(r, "stone", 5)));
    core.survival.inv.set(12, Some(stack(r, "stone", 20)));
    let direct = core.survival.clone();
    st.insert(7, core, 0);
    (st, direct)
}

#[test]
fn clicks_match_transfer_functions() {
    let (mut st, mut d) = seeded();
    let r = st.registry_arc();
    let script = [
        (0u16, 0u8),
        (1, 0),
        (2, 0),
        (5, 1),
        (1, 1),
        (2, 1),
        (0, 1),
        (3, 0),
    ];
    for (slot, button) in script {
        run(&mut st, &intent(7, inv(InvKind::Click, slot, 0, button))).unwrap();
        let s = d.inv.slot_mut(slot as usize);
        if button == 0 {
            click_left(&r, s, &mut d.cursor);
        } else {
            click_right(&r, s, &mut d.cursor);
        }
        assert_eq!(
            st.core(7).unwrap().survival,
            d,
            "after click {slot}/{button}"
        );
    }
    run(&mut st, &intent(7, inv(InvKind::Click, 0, 0, 2))).unwrap();
    collect_to_cursor(&r, &mut d.inv, &mut d.cursor);
    assert_eq!(st.core(7).unwrap().survival, d);
}

#[test]
fn drag_matches_transfer_function() {
    for (button, one_each) in [(0u8, false), (1, true)] {
        let (mut st, mut d) = seeded();
        let r = st.registry_arc();
        run(&mut st, &intent(7, inv(InvKind::Click, 0, 0, 0))).unwrap();
        click_left(&r, d.inv.slot_mut(0), &mut d.cursor);
        run(&mut st, &intent(7, inv(InvKind::Drag, 3, 8, button))).unwrap();
        drag(&r, &mut d.inv, &[3, 4, 5, 6, 7, 8], &mut d.cursor, one_each);
        assert_eq!(st.core(7).unwrap().survival, d);
        assert_eq!(total(&st, 7, "log"), 70);
    }
}

#[test]
fn quick_move_and_select_match() {
    let (mut st, mut d) = seeded();
    let r = st.registry_arc();
    for slot in [12u16, 2, 0] {
        run(&mut st, &intent(7, inv(InvKind::QuickMove, slot, 0, 0))).unwrap();
        let to = if usize::from(slot) < HOTBAR {
            HOTBAR..d.inv.len()
        } else {
            0..HOTBAR
        };
        quick_move_within(&r, &mut d.inv, usize::from(slot), to);
        assert_eq!(st.core(7).unwrap().survival, d);
    }
    run(&mut st, &intent(7, inv(InvKind::Select, 4, 0, 0))).unwrap();
    d.select(4);
    assert_eq!(st.core(7).unwrap().survival.selected, 4);
    assert_eq!(st.core(7).unwrap().survival, d);
}

#[test]
fn invalid_slots_and_buttons_reject_without_change() {
    let (mut st, _) = seeded();
    let before = st.core(7).unwrap().clone();
    for op in [
        inv(InvKind::Click, 999, 0, 0),
        inv(InvKind::Click, 0, 0, 9),
        inv(InvKind::Select, 20, 0, 0),
        inv(InvKind::Drag, 5, 2, 0),
        inv(InvKind::Drag, 0, 99, 0),
    ] {
        assert!(run(&mut st, &intent(7, op)).is_err());
    }
    assert!(run(&mut st, &intent(8, inv(InvKind::Click, 0, 0, 0))).is_err());
    assert_eq!(st.core(7).unwrap(), &before);
    assert_eq!(st.rev(7), 1);
}

#[test]
fn inv_ops_act_on_the_active_mode_only() {
    let (mut st, _) = seeded();
    run(&mut st, &intent(7, Op::SwitchMode(Mode::Creative))).unwrap();
    run(&mut st, &intent(7, inv(InvKind::Click, 0, 0, 0))).unwrap();
    let c = st.core(7).unwrap();
    assert_eq!(c.mode, Mode::Creative);
    assert!(c.creative.cursor.0.is_none() && c.survival.cursor.0.is_none());
    assert_eq!(c.survival.inv.get(0).unwrap().count, 60);
}

/// 整理规则：按物品标识（log 在 stone 前）合并并把空格落在末尾，锁定的格不动；
/// 数量多的在前时 stone 25 排在 log 之前。期望值手算。
#[test]
fn sort_rules_merge_and_respect_locks() {
    let build = || {
        let mut st = state_with(&[]);
        let r = st.registry();
        let mut core = PlayerCore::new(pose());
        core.survival.inv.set(10, Some(stack(r, "stone", 5)));
        core.survival.inv.set(12, Some(stack(r, "log", 20)));
        core.survival.inv.set(15, Some(stack(r, "log", 3)));
        core.survival.inv.set(20, Some(stack(r, "stone", 20)));
        core.survival.locked = vec![12];
        st.insert(7, core, 0);
        st
    };
    let held = |st: &mw_mod_player::PlayersState, i: usize| {
        st.core(7)
            .unwrap()
            .survival
            .inv
            .get(i)
            .map(|s| (st.registry().get(s.item).key.clone(), s.count))
    };
    // 按物品标识：未锁的 log 3、stone 25 依次排进第 9、10 格；锁定的第 12 格仍是 log 20。
    let mut st = build();
    run(&mut st, &intent(7, inv(InvKind::Sort, 0, 0, 1))).unwrap();
    assert_eq!(held(&st, 9), Some(("log".into(), 3)));
    assert_eq!(held(&st, 10), Some(("stone".into(), 25)));
    assert_eq!(held(&st, 12), Some(("log".into(), 20)));
    assert_eq!(held(&st, 15), None);
    assert_eq!(held(&st, 20), None);
    // 数量多的在前：stone 25 先于 log 3。
    let mut st = build();
    run(&mut st, &intent(7, inv(InvKind::Sort, 0, 0, 2))).unwrap();
    assert_eq!(held(&st, 9), Some(("stone".into(), 25)));
    assert_eq!(held(&st, 10), Some(("log".into(), 3)));
    // 未知规则编号被拒绝，背包不变。
    let mut st = build();
    assert!(run(&mut st, &intent(7, inv(InvKind::Sort, 0, 0, 9))).is_err());
    assert_eq!(held(&st, 20), Some(("stone".into(), 20)));
}

#[test]
fn trinket_slots_are_reachable_through_the_section_op() {
    let mut st = state_with(&[]);
    let r = st.registry_arc();
    let belt = stack(&r, "base:trinket_swift_belt_1", 1);
    let mut core = PlayerCore::new(pose());
    core.survival.cursor.0 = Some(belt);
    st.insert(7, core, 0);
    // 4 号格是腰带槽。
    run(&mut st, &intent(7, inv(InvKind::Section, 4, 6, 0))).unwrap();
    assert_eq!(st.core(7).unwrap().survival.trinkets.get(4), Some(belt));
    run(&mut st, &intent(7, inv(InvKind::Section, 4, 6, 2))).unwrap();
    let after = &st.core(7).unwrap().survival;
    assert_eq!(after.trinkets.get(4), None);
    assert_eq!(total(&st, 7, "base:trinket_swift_belt_1"), 1);
}

#[test]
fn armor_slots_section_quick_move_and_damage_op_work() {
    use mw_items::{ItemRegistry, ItemStack};
    use mw_mod_player::PlayersState;
    use std::sync::Arc;
    let reg = Arc::new(
        ItemRegistry::from_json(
            r#"{"items":[
                {"key":"iron_helmet","name":"铁头盔","category":"tool","max_stack":1,
                 "armor":{"slot":"head","defense":2,"toughness":1,"knockback_resistance_permille":50,"max_durability":10}}
            ]}"#,
        )
        .unwrap(),
    );
    let mut st = PlayersState::new(reg.clone());
    let helm = ItemStack::new(reg.id("iron_helmet").unwrap(), 1);
    let mut core = PlayerCore::new(pose());
    core.survival.inv.set(0, Some(helm));
    st.insert(7, core, 0);

    // QuickMove 自动穿戴到头盔槽（区域 7、格 0）。
    run(&mut st, &intent(7, inv(InvKind::QuickMove, 0, 0, 0))).unwrap();
    assert_eq!(st.core(7).unwrap().survival.armor.get(0), Some(helm));
    assert_eq!(st.core(7).unwrap().survival.inv.get(0), None);

    // 受损 20 点原始伤害 -> 扣 5 点耐久。
    run(&mut st, &intent(7, Op::DamageArmor { raw_damage: 20 })).unwrap();
    let worn = st.core(7).unwrap().survival.armor.get(0).unwrap();
    assert_eq!(reg.armor_durability(worn), Some((5, 10)));

    // 经 Section 7 button=2 卸回主背包，保留耐久。
    run(&mut st, &intent(7, inv(InvKind::Section, 0, 7, 2))).unwrap();
    assert_eq!(st.core(7).unwrap().survival.armor.get(0), None);
    assert_eq!(
        reg.armor_durability(st.core(7).unwrap().survival.inv.get(0).unwrap()),
        Some((5, 10))
    );

    // 穿回并损毁。
    run(&mut st, &intent(7, inv(InvKind::QuickMove, 0, 0, 0))).unwrap();
    run(&mut st, &intent(7, Op::DamageArmor { raw_damage: 20 })).unwrap();
    assert_eq!(st.core(7).unwrap().survival.armor.get(0), None);
}
