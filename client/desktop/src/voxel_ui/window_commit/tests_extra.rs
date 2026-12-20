//! 窗口提交的测试（续）：锁定、丢出、创造取物、副手。

use super::tests::{click, dirt, push_op, setup};
use super::*;
use mw_player::FrameInput;
use mw_ui::slot_ops::{KIND_CLICK, KIND_LOCK, KIND_PALETTE, KIND_THROW};
use mw_ui::slots::Region;

#[test]
fn an_offhand_click_in_the_inventory_window_goes_through_the_action() {
    let (mut g, mut vui, _) = setup();
    let stack = dirt(&vui, 5);
    vui.ui.with_survival(|s| s.inv.cursor.0 = Some(stack));
    vui.ui.ui.open_inventory(false);
    vui.snapshot_window(&mut g);
    vui.ui.with_survival(|s| {
        s.inv.cursor.0 = None;
        s.inv.off.set(0, Some(stack));
    });
    let mut op = click(Region::Off, KIND_CLICK);
    op.slot = 0;
    push_op(&mut vui, op);
    vui.stage_window_ops(&mut g);
    assert_eq!(vui.local.staged.len(), 1);
    assert_eq!(vui.ui.player().off.get(0), None, "预测被撤销");
    for _ in 0..3 {
        vui.frame(&mut g, &FrameInput::default(), 0.05);
    }
    assert_eq!(vui.ui.player().off.get(0), Some(stack));
    assert_eq!(vui.ui.player().cursor.0, None);
}

#[test]
fn locking_a_slot_goes_through_the_action_and_survives_the_frame() {
    let (mut g, mut vui, _) = setup();
    vui.ui.ui.open_inventory(false);
    vui.snapshot_window(&mut g);
    vui.ui.with_survival(|s| s.inv.toggle_lock(12));
    let mut op = click(Region::Player, KIND_LOCK);
    op.slot = 12;
    push_op(&mut vui, op);
    vui.stage_window_ops(&mut g);
    assert_eq!(vui.local.staged.len(), 1);
    assert!(vui.ui.player().locked.is_empty(), "预测被撤销");
    for _ in 0..3 {
        vui.frame(&mut g, &FrameInput::default(), 0.05);
    }
    assert_eq!(vui.ui.player().locked, vec![12]);
}

#[test]
fn dropping_the_cursor_outside_the_panel_goes_through_a_throw_action() {
    let (mut g, mut vui, _) = setup();
    let stack = dirt(&vui, 5);
    vui.ui.with_survival(|s| s.inv.cursor.0 = Some(stack));
    vui.ui.ui.open_inventory(false);
    vui.snapshot_window(&mut g);
    // 界面的预测：光标上丢出 2 件，余 3 件。
    vui.ui
        .with_survival(|s| s.inv.cursor.0 = Some(stack.with_count(3)));
    let mut op = click(Region::Player, KIND_THROW);
    op.count = 2;
    push_op(&mut vui, op);
    vui.stage_window_ops(&mut g);
    assert_eq!(vui.local.staged.len(), 1);
    assert_eq!(vui.ui.player().cursor.0, Some(stack), "预测被撤销");
    assert!(
        vui.swallow_drop(stack.with_count(2)),
        "随后的 Drop 事件不再直接丢"
    );
    assert!(!vui.swallow_drop(stack.with_count(2)), "只销一次");
    for _ in 0..3 {
        vui.frame(&mut g, &FrameInput::default(), 0.05);
    }
    assert_eq!(vui.ui.player().cursor.0, Some(stack.with_count(3)));
    let id = stack.item.0;
    let on_ground: u32 = g
        .loose_items()
        .filter(|d| d.item == id)
        .map(|d| d.count)
        .sum();
    assert_eq!(on_ground, 2);
}

#[test]
fn a_creative_palette_click_goes_through_the_palette_action() {
    let (mut g, mut vui, _) = setup();
    assert!(vui.ui.set_mode(crate::survival::Mode::Creative));
    vui.ui.ui.set_creative(true);
    vui.ui.ui.open_inventory(false);
    assert!(vui.ui.window_open(), "创造物品栏也是窗口");
    vui.snapshot_window(&mut g);
    let id = vui.ui.items().id("dirt").unwrap();
    let full = ItemStack::new(id, vui.ui.items().max_stack(id));
    vui.ui.with_survival(|s| s.inv.cursor.0 = Some(full));
    let mut op = click(Region::Player, KIND_PALETTE);
    (op.slot, op.slot2) = ((id.0 & 0xffff) as u16, (id.0 >> 16) as u16);
    push_op(&mut vui, op);
    vui.stage_window_ops(&mut g);
    assert_eq!(vui.local.staged.len(), 1);
    assert_eq!(vui.ui.player().cursor.0, None, "预测被撤销");
    for _ in 0..3 {
        vui.frame(&mut g, &FrameInput::default(), 0.05);
    }
    assert_eq!(vui.ui.player().cursor.0, Some(full));
}

#[test]
fn equipping_a_strap_goes_through_the_action_and_grows_the_inventory() {
    let (mut g, mut vui, _) = setup();
    let strap = ItemStack::new(vui.ui.items().id("strap").unwrap(), 1);
    vui.ui.with_survival(|s| s.inv.cursor.0 = Some(strap));
    vui.ui.ui.open_inventory(false);
    vui.snapshot_window(&mut g);
    let base = vui.ui.player().inv.len();
    // 预测：背带落进升级槽，主背包随之扩容。
    vui.ui.with_survival(|s| {
        s.inv.cursor.0 = None;
        s.inv.upgrades.set(0, Some(strap));
        s.inv.sync(s.items);
    });
    let mut op = click(Region::Upgrade, KIND_CLICK);
    op.slot = 0;
    push_op(&mut vui, op);
    vui.stage_window_ops(&mut g);
    assert_eq!(vui.local.staged.len(), 1);
    assert_eq!(vui.ui.player().inv.len(), base, "预测被撤销");
    for _ in 0..3 {
        vui.frame(&mut g, &FrameInput::default(), 0.05);
    }
    assert_eq!(vui.ui.player().upgrades.get(0), Some(strap));
    assert_eq!(vui.ui.player().inv.len(), base + 9);
    assert_eq!(vui.ui.player().cursor.0, None);
}

#[test]
fn taking_a_crafting_result_goes_through_the_craft_action() {
    let (mut g, mut vui, _) = setup();
    let id = |k: &str| vui.ui.items().id(k).unwrap();
    let (log, plank) = (id("log"), id("plank"));
    vui.ui
        .with_survival(|s| s.inv.grid.set(0, Some(ItemStack::new(log, 2))));
    vui.ui.ui.open_inventory(false);
    vui.snapshot_window(&mut g);
    // 预测：一份成品放到光标，格里少一块。
    vui.ui.with_survival(|s| {
        s.inv.grid.set(0, Some(ItemStack::new(log, 1)));
        s.inv.cursor.0 = Some(ItemStack::new(plank, 4));
    });
    let mut op = click(Region::Result, mw_ui::slot_ops::KIND_CRAFT);
    op.slot2 = 2;
    push_op(&mut vui, op);
    vui.stage_window_ops(&mut g);
    assert_eq!(vui.local.staged.len(), 1);
    assert_eq!(vui.ui.player().cursor.0, None, "预测被撤销");
    for _ in 0..3 {
        vui.frame(&mut g, &FrameInput::default(), 0.05);
    }
    assert_eq!(vui.ui.player().cursor.0, Some(ItemStack::new(plank, 4)));
    assert_eq!(vui.ui.player().grid.get(0), Some(ItemStack::new(log, 1)));
}

#[test]
fn closing_the_window_returns_the_grid_through_grid_clear() {
    let (mut g, mut vui, _) = setup();
    let log = vui.ui.items().id("log").unwrap();
    let stack = ItemStack::new(log, 3);
    vui.ui.with_survival(|s| s.inv.grid.set(1, Some(stack)));
    vui.ui.ui.open_inventory(false);
    vui.snapshot_window(&mut g);
    // 预测：关窗时格里的物品直接回到背包。
    vui.ui.with_survival(|s| {
        s.inv.grid.set(1, None);
        s.inv.give(s.items, stack);
    });
    let mut op = click(Region::Grid, mw_ui::slot_ops::KIND_GRID_CLEAR);
    op.slot = 0;
    push_op(&mut vui, op);
    vui.stage_window_ops(&mut g);
    assert_eq!(vui.local.staged.len(), 1);
    assert!(vui.swallow_drop(stack), "放不下的直接丢出被压下");
    assert_eq!(vui.ui.player().grid.get(1), Some(stack), "预测被撤销");
    for _ in 0..3 {
        vui.frame(&mut g, &FrameInput::default(), 0.05);
    }
    assert_eq!(vui.ui.player().grid.get(1), None);
    assert_eq!(vui.ui.player().inv.count(log), 3);
}

#[test]
fn a_drag_over_scattered_cells_goes_through_place_actions() {
    let (mut g, mut vui, _) = setup();
    let stack = dirt(&vui, 6);
    vui.ui.with_survival(|s| s.inv.cursor.0 = Some(stack));
    vui.ui.ui.open_inventory(false);
    vui.snapshot_window(&mut g);
    vui.ui.with_survival(|s| {
        s.inv.cursor.0 = None;
        s.inv.inv.set(10, Some(stack.with_count(3)));
        s.inv.inv.set(14, Some(stack.with_count(3)));
    });
    for slot in [10, 14] {
        let mut op = click(Region::Player, mw_ui::slot_ops::KIND_PLACE);
        (op.slot, op.count) = (slot, 3);
        push_op(&mut vui, op);
    }
    vui.stage_window_ops(&mut g);
    assert_eq!(vui.local.staged.len(), 2);
    assert_eq!(vui.ui.player().inv.get(10), None, "预测被撤销");
    for _ in 0..3 {
        vui.frame(&mut g, &FrameInput::default(), 0.05);
    }
    assert_eq!(vui.ui.player().inv.get(10), Some(stack.with_count(3)));
    assert_eq!(vui.ui.player().inv.get(14), Some(stack.with_count(3)));
    assert_eq!(vui.ui.player().cursor.0, None);
}
