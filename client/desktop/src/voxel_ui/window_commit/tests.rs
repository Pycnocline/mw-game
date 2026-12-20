//! 窗口提交的测试。

use super::*;
use mw_items::ItemStack;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_ui::slot_ops::{SlotOp, KIND_CLICK, KIND_LOCK, KIND_OTHER, KIND_QUICK, KIND_THROW};
use mw_ui::slots::Region;
use mw_world::BlockRegistry;

fn setup() -> (VoxelGame, VoxelUi, BlockPos) {
    setup_with("base:chest")
}

fn setup_with(block: &str) -> (VoxelGame, VoxelUi, BlockPos) {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 2026, cfg).unwrap();
    for _ in 0..300 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let feet = g.player().body.pos;
    let at = BlockPos::new(feet.x as i32 + 2, feet.y as i32, feet.z as i32);
    g.set_block(at, g.registry().lookup(block).unwrap());
    g.frame(&FrameInput::default(), 0.016);
    let vui = VoxelUi::new(&g).unwrap();
    (g, vui, at)
}

fn dirt(vui: &VoxelUi, n: u32) -> ItemStack {
    ItemStack::new(vui.ui.items().id("dirt").unwrap(), n)
}

fn push_op(vui: &mut VoxelUi, op: SlotOp) {
    match &mut vui.ui.ui.screen {
        mw_ui::Screen::Machine(s) => s.panel.ops.push(op),
        mw_ui::Screen::Inventory(s) => s.panel.ops.push(op),
        _ => {}
    }
}

fn click(region: Region, kind: u8) -> SlotOp {
    SlotOp {
        region,
        kind,
        slot: 0,
        slot2: 0,
        button: 0,
        count: 0,
    }
}

/// 模拟界面的预测：箱格 0 的整堆拿到光标，并记一条左键点选。
fn predict_pick_up(g: &mut VoxelGame, vui: &mut VoxelUi, at: BlockPos, stack: ItemStack) {
    g.chest_at(at).unwrap().write().unwrap().set_slot(0, None);
    vui.ui.with_survival(|s| s.inv.cursor.0 = Some(stack));
    push_op(vui, click(Region::Machine, KIND_CLICK));
}

#[test]
fn a_clean_chest_click_is_undone_then_redone_by_the_action() {
    let (mut g, mut vui, at) = setup();
    let stack = dirt(&vui, 8);
    g.chest_at(at)
        .unwrap()
        .write()
        .unwrap()
        .set_slot(0, Some(stack));
    vui.open_chest(&mut g, at);
    vui.snapshot_window(&mut g);
    predict_pick_up(&mut g, &mut vui, at, stack);
    vui.stage_window_ops(&mut g);
    let slot = |g: &mut VoxelGame| g.chest_at(at).unwrap().read().unwrap().slots()[0];
    assert_eq!(slot(&mut g), Some(stack), "预测被撤销，箱子回到原样");
    assert_eq!(vui.ui.player().cursor.0, None);
    assert_eq!(vui.local.staged.len(), 1);
    for _ in 0..3 {
        vui.frame(&mut g, &FrameInput::default(), 0.05);
    }
    assert_eq!(slot(&mut g), None, "动作把整堆交给了光标");
    assert_eq!(vui.ui.player().cursor.0, Some(stack));
    assert!(vui.local.staged.is_empty());
}

#[test]
fn quick_moving_a_slot_into_the_chest_goes_through_the_container_domain() {
    let (mut g, mut vui, at) = setup();
    let stack = dirt(&vui, 8);
    vui.ui.with_survival(|s| s.inv.inv.set(3, Some(stack)));
    vui.open_chest(&mut g, at);
    vui.snapshot_window(&mut g);
    // 界面的预测：背包格 3 清空，整堆进了箱格 0。
    vui.ui.with_survival(|s| s.inv.inv.set(3, None));
    g.chest_at(at)
        .unwrap()
        .write()
        .unwrap()
        .set_slot(0, Some(stack));
    let mut op = click(Region::Player, KIND_QUICK);
    (op.slot, op.count) = (3, 8);
    push_op(&mut vui, op);
    vui.stage_window_ops(&mut g);
    assert_eq!(vui.local.staged.len(), 1, "只动了主格和箱格，预测被撤销");
    assert_eq!(g.chest_at(at).unwrap().read().unwrap().slots()[0], None);
    for _ in 0..3 {
        vui.frame(&mut g, &FrameInput::default(), 0.05);
    }
    let first = g.chest_at(at).unwrap().read().unwrap().slots()[0];
    assert_eq!(first, Some(stack), "动作把整堆放进了箱子");
    assert_eq!(vui.ui.player().inv.get(3), None);
}

#[test]
fn an_untranslatable_operation_keeps_the_prediction() {
    let (mut g, mut vui, at) = setup();
    let stack = dirt(&vui, 8);
    g.chest_at(at)
        .unwrap()
        .write()
        .unwrap()
        .set_slot(0, Some(stack));
    vui.open_chest(&mut g, at);
    vui.snapshot_window(&mut g);
    predict_pick_up(&mut g, &mut vui, at, stack);
    push_op(&mut vui, click(Region::Player, KIND_OTHER));
    vui.stage_window_ops(&mut g);
    assert!(vui.local.staged.is_empty());
    assert_eq!(vui.ui.player().cursor.0, Some(stack), "预测原样保留");
    assert_eq!(g.chest_at(at).unwrap().read().unwrap().slots()[0], None);
}

#[test]
fn a_prediction_that_touched_other_fields_keeps_the_prediction() {
    let (mut g, mut vui, at) = setup();
    let stack = dirt(&vui, 8);
    g.chest_at(at)
        .unwrap()
        .write()
        .unwrap()
        .set_slot(0, Some(stack));
    vui.open_chest(&mut g, at);
    vui.snapshot_window(&mut g);
    predict_pick_up(&mut g, &mut vui, at, stack);
    vui.ui.with_survival(|s| s.inv.selected = 5);
    vui.stage_window_ops(&mut g);
    assert!(vui.local.staged.is_empty());
    assert_eq!(vui.ui.player().selected, 5);
}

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
fn a_main_grid_click_in_the_inventory_window_goes_through_the_action_too() {
    let (mut g, mut vui, _) = setup();
    let stack = dirt(&vui, 5);
    vui.ui.with_survival(|s| s.inv.inv.set(3, Some(stack)));
    vui.ui.ui.open_inventory(false);
    vui.snapshot_window(&mut g);
    // 预测：左键点第 3 格，整堆拿到光标。
    vui.ui.with_survival(|s| {
        s.inv.inv.set(3, None);
        s.inv.cursor.0 = Some(stack);
    });
    let mut op = click(Region::Player, KIND_CLICK);
    op.slot = 3;
    push_op(&mut vui, op);
    vui.stage_window_ops(&mut g);
    assert_eq!(vui.ui.player().inv.get(3), Some(stack), "预测被撤销");
    assert_eq!(vui.local.staged.len(), 1);
    for _ in 0..3 {
        vui.frame(&mut g, &FrameInput::default(), 0.05);
    }
    assert_eq!(vui.ui.player().inv.get(3), None);
    assert_eq!(vui.ui.player().cursor.0, Some(stack));
}

#[test]
fn a_fuel_click_in_the_furnace_window_goes_through_the_container_domain() {
    let (mut g, mut vui, at) = setup_with("base:furnace");
    let coal = ItemStack::new(vui.ui.items().id("coal").unwrap(), 4);
    vui.ui.with_survival(|s| s.inv.cursor.0 = Some(coal));
    vui.open_furnace(&mut g, at);
    vui.snapshot_window(&mut g);
    // 预测：左键点燃料格（2 号），光标上的煤放进去。
    g.furnace_at(at)
        .unwrap()
        .write()
        .unwrap()
        .set_slot(2, Some(coal), 64);
    vui.ui.with_survival(|s| s.inv.cursor.0 = None);
    let mut op = click(Region::Machine, KIND_CLICK);
    op.slot = 2;
    push_op(&mut vui, op);
    vui.stage_window_ops(&mut g);
    let fuel = |g: &mut VoxelGame| g.furnace_at(at).unwrap().read().unwrap().fuel;
    assert_eq!(fuel(&mut g), None, "预测被撤销");
    assert_eq!(vui.ui.player().cursor.0, Some(coal));
    for _ in 0..3 {
        vui.frame(&mut g, &FrameInput::default(), 0.05);
    }
    assert_eq!(fuel(&mut g), Some(coal), "动作把煤放进了燃料槽");
    assert_eq!(vui.ui.player().cursor.0, None);
}
