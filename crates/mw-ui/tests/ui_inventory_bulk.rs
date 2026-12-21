use mw_items::PlayerInv;
use mw_ui::slots::Region;
use mw_ui::{Button, Data, DrawList, Settings, Ui, UiEvent};
mod common;
use common::*;

#[test]
fn middle_click_locks_a_slot_so_sorting_leaves_it_alone() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    p.inv.set(20, Some(stack(&w, "log", 1)));
    p.inv.set(12, Some(stack(&w, "stick", 1)));
    ui.open_inventory(false);
    click(
        &mut ui,
        &d,
        &mut p,
        Region::Player,
        20,
        Button::Middle,
        false,
    );
    assert_eq!(p.locked, vec![20]);
    let mut out = DrawList::default();
    ui.draw(&d, &p, None, &mut out);
    // 空白处中键整理：锁定的格不动。
    ui.event(&UiEvent::Move { x: 2.0, y: 2.0 }, &d, &mut p, None);
    press(&mut ui, &d, &mut p, Button::Middle, false);
    release(&mut ui, &d, &mut p, Button::Middle);
    assert_eq!(p.inv.get(20), Some(stack(&w, "log", 1)));
    click(
        &mut ui,
        &d,
        &mut p,
        Region::Player,
        20,
        Button::Middle,
        false,
    );
    assert!(p.locked.is_empty());
}

#[test]
fn shift_double_click_moves_every_stack_of_the_same_item() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    for i in [10, 14, 20] {
        p.inv.set(i, Some(stack(&w, "log", 5)));
    }
    p.inv.set(11, Some(stack(&w, "stick", 5)));
    ui.open_inventory(false);
    let r = slot_rect(&ui, Region::Player, 10);
    goto(&mut ui, &d, &mut p, r);
    ui.event(&UiEvent::DoubleClick { shift: true }, &d, &mut p, None);
    let logs: u32 = (0..9)
        .filter_map(|i| p.inv.get(i))
        .filter(|s| s.item == w.items.id("log").unwrap())
        .map(|s| s.count)
        .sum();
    assert_eq!(logs, 15, "三堆原木都进了快捷栏");
    assert_eq!(p.inv.get(11), Some(stack(&w, "stick", 5)), "别的物品不动");
}

#[test]
fn f_swaps_hands_and_the_offhand_slot_takes_items() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    p.inv.set(0, Some(stack(&w, "log", 3)));
    ui.event(&UiEvent::Key(mw_ui::Key::SwapHands), &d, &mut p, None);
    assert_eq!(p.off_held(), Some(stack(&w, "log", 3)));
    assert!(p.held().is_none());
    ui.open_inventory(false);
    click(&mut ui, &d, &mut p, Region::Off, 0, Button::Left, false);
    assert_eq!(p.cursor.0, Some(stack(&w, "log", 3)), "副手格能点起");
}
