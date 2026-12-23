use mw_items::PlayerInv;
use mw_ui::slots::Region;
use mw_ui::{Button, Data, DrawCmd, DrawList, Key, Rect, Screen, Settings, Ui, UiAction, UiEvent};
mod common;
use common::*;

#[test]
fn hud_keys_select_hotbar_and_open_screens() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    ui.event(&UiEvent::Key(Key::Number(4)), &d, &mut p, None);
    assert_eq!(p.selected, 3);
    ui.event(&UiEvent::Scroll(-4), &d, &mut p, None);
    assert_eq!(p.selected, 8);
    assert!(!ui.wants_pointer());
    let a = ui.event(&UiEvent::Key(Key::Inventory), &d, &mut p, None);
    assert_eq!(a, vec![UiAction::Opened]);
    assert!(ui.wants_pointer());
    let a = ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
    assert_eq!(a, vec![UiAction::Closed]);
    assert!(!ui.wants_pointer());
}

#[test]
fn craft_planks_with_the_mouse_then_shift_craft_all() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    p.inv.set(9, Some(stack(&w, "log", 3)));
    ui.open_inventory(false);
    click(&mut ui, &d, &mut p, Region::Player, 9, Button::Left, false);
    assert_eq!(p.cursor.0, Some(stack(&w, "log", 3)));
    click(&mut ui, &d, &mut p, Region::Grid, 0, Button::Left, false);
    click(&mut ui, &d, &mut p, Region::Result, 0, Button::Left, false);
    assert_eq!(p.cursor.0, Some(stack(&w, "plank", 4)));
    click(&mut ui, &d, &mut p, Region::Result, 0, Button::Left, true);
    assert_eq!(p.inv.count(w.items.id("plank").unwrap()), 8);
    assert_eq!(p.cursor.0, Some(stack(&w, "plank", 4)));
    let out = ui.event(&UiEvent::Key(Key::Inventory), &d, &mut p, None);
    assert_eq!(out, vec![UiAction::Closed]);
    assert_eq!(p.cursor.0, None);
    assert_eq!(p.inv.count(w.items.id("plank").unwrap()), 12);
}

#[test]
fn result_slot_refuses_mismatched_cursor_and_close_returns_grid_items() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    p.inv.set(9, Some(stack(&w, "log", 2)));
    p.inv.set(10, Some(stack(&w, "stone", 5)));
    ui.open_inventory(false);
    click(&mut ui, &d, &mut p, Region::Player, 9, Button::Left, false);
    click(&mut ui, &d, &mut p, Region::Grid, 0, Button::Left, false);
    click(&mut ui, &d, &mut p, Region::Player, 10, Button::Left, false);
    click(&mut ui, &d, &mut p, Region::Result, 0, Button::Left, false);
    assert_eq!(p.cursor.0, Some(stack(&w, "stone", 5)));
    ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
    assert_eq!(p.inv.count(w.items.id("log").unwrap()), 2);
    assert_eq!(p.inv.count(w.items.id("stone").unwrap()), 5);
    // 关窗退回留下一条记录，窗口已经关了也取得到。
    let ops = ui.take_slot_ops();
    assert!(ops
        .iter()
        .any(|o| o.kind == mw_ui::slot_ops::KIND_GRID_CLEAR));
    assert!(ui.take_slot_ops().is_empty());
}

#[test]
fn drag_over_grid_splits_evenly_and_outside_click_drops() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    p.inv.set(9, Some(stack(&w, "log", 6)));
    ui.open_inventory(true);
    click(&mut ui, &d, &mut p, Region::Player, 9, Button::Left, false);
    let r0 = slot_rect(&ui, Region::Grid, 0);
    goto(&mut ui, &d, &mut p, r0);
    press(&mut ui, &d, &mut p, Button::Left, false);
    for i in 1..3 {
        let r = slot_rect(&ui, Region::Grid, i);
        goto(&mut ui, &d, &mut p, r);
    }
    release(&mut ui, &d, &mut p, Button::Left);
    assert_eq!([0, 1, 2].map(|i| p.grid.get(i).unwrap().count), [2, 2, 2]);
    assert_eq!(p.cursor.0, None);
    p.cursor.0 = Some(stack(&w, "sand", 3));
    ui.event(&UiEvent::Move { x: 2.0, y: 2.0 }, &d, &mut p, None);
    let a = press(&mut ui, &d, &mut p, Button::Right, false);
    assert_eq!(a, vec![UiAction::Drop(stack(&w, "sand", 1))]);
    assert_eq!(p.cursor.0, Some(stack(&w, "sand", 2)));
}

#[test]
fn middle_click_sorts_main_but_not_hotbar() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    p.inv.set(0, Some(stack(&w, "sand", 1)));
    p.inv.set(20, Some(stack(&w, "stone", 1)));
    p.inv.set(30, Some(stack(&w, "iron_pick", 1)));
    ui.open_inventory(false);
    ui.event(&UiEvent::Move { x: 1.0, y: 1.0 }, &d, &mut p, None);
    press(&mut ui, &d, &mut p, Button::Middle, false);
    assert_eq!(p.inv.get(0), Some(stack(&w, "sand", 1)));
    assert_eq!(p.inv.get(9), Some(stack(&w, "iron_pick", 1)));
    assert_eq!(p.inv.get(10), Some(stack(&w, "stone", 1)));
}

#[test]
fn inventory_layout_is_inside_screen_and_slots_do_not_overlap() {
    let w = world();
    let _ = w;
    for dim in [2, 3] {
        let mut ui = Ui::new(SIZE, Settings::default());
        ui.open_inventory(dim == 3);
        let Screen::Inventory(s) = &ui.screen else {
            panic!()
        };
        let rects: Vec<Rect> = s.panel.slots.iter().map(|(r, _)| *r).collect();
        for (i, a) in rects.iter().enumerate() {
            assert!(a.x >= 0.0 && a.y >= 0.0 && a.right() <= SIZE.0 && a.bottom() <= SIZE.1);
            for b in &rects[i + 1..] {
                let apart =
                    a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y;
                assert!(apart, "格子重叠 {a:?} {b:?}");
            }
        }
        // 装备槽、副手、饰品和护甲只在随身界面，工作台界面只放合成。
        let equipment = if dim == 2 { 5 + 1 + 1 + 6 + 4 } else { 0 };
        assert_eq!(rects.len(), 36 + dim * dim + 1 + equipment);
    }
}

#[test]
fn hud_draws_one_item_per_filled_slot_and_names_held_item() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    p.inv.set(0, Some(stack(&w, "torch", 12)));
    p.inv.set(3, Some(stack(&w, "gear", 1)));
    let mut list = DrawList::default();
    ui.draw(&d, &p, None, &mut list);
    assert_eq!(
        list.cmds
            .iter()
            .filter(|c| matches!(c, DrawCmd::Item { .. }))
            .count(),
        2
    );
    let texts: Vec<&str> = list.texts().collect();
    assert!(texts.contains(&"12") && texts.contains(&"火把"));
}

fn aim(ui: &mut Ui, d: &Data, p: &mut PlayerInv, region: Region, index: usize) {
    // 先让界面按当前背包重排，再按新位置瞄准。
    ui.event(&UiEvent::Move { x: 0.0, y: 0.0 }, d, p, None);
    let Screen::Inventory(s) = &ui.screen else {
        panic!()
    };
    let (r, _) = *s
        .panel
        .slots
        .iter()
        .find(|(_, t)| t.region == region && t.index == index)
        .expect("格子存在");
    ui.event(
        &UiEvent::Move {
            x: r.x + 4.0,
            y: r.y + 4.0,
        },
        d,
        p,
        None,
    );
}

#[test]
fn equipping_straps_and_packs_grows_the_screen_and_guards_the_slots() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (
        Ui::new((960.0, 640.0), Settings::default()),
        PlayerInv::new(),
    );
    p.sync(&w.items);
    p.inv.set(0, Some(stack(&w, "strap", 1)));
    p.inv.set(3, Some(stack(&w, "strap", 1)));
    p.inv.set(1, Some(stack(&w, "pouch", 1)));
    p.inv.set(2, Some(stack(&w, "stone", 5)));
    ui.open_inventory(false);
    let count = |ui: &Ui, region| {
        let Screen::Inventory(s) = &ui.screen else {
            panic!()
        };
        s.panel
            .slots
            .iter()
            .filter(|(_, t)| t.region == region)
            .count()
    };
    assert_eq!(
        (count(&ui, Region::Player), count(&ui, Region::Pack)),
        (36, 0)
    );
    // 放不对的部件被拒绝：石头进不了升级槽
    aim(&mut ui, &d, &mut p, Region::Player, 2);
    press(&mut ui, &d, &mut p, Button::Left, false);
    aim(&mut ui, &d, &mut p, Region::Upgrade, 0);
    press(&mut ui, &d, &mut p, Button::Left, false);
    assert_eq!(p.upgrades.get(0), None);
    press(&mut ui, &d, &mut p, Button::Left, false);
    // Shift 点击背带和布袋直接装上
    aim(&mut ui, &d, &mut p, Region::Player, 0);
    press(&mut ui, &d, &mut p, Button::Left, true);
    aim(&mut ui, &d, &mut p, Region::Player, 3);
    press(&mut ui, &d, &mut p, Button::Left, true);
    aim(&mut ui, &d, &mut p, Region::Player, 1);
    press(&mut ui, &d, &mut p, Button::Left, true);
    assert_eq!(p.capacity(&w.items), 54);
    assert_eq!(p.pack.len(), 9);
    ui.event(&UiEvent::Move { x: 0.0, y: 0.0 }, &d, &mut p, None);
    assert_eq!(
        (count(&ui, Region::Player), count(&ui, Region::Pack)),
        (54, 9)
    );
    // 摘下一条背带，多出来的物品挪进剩余空位
    p.inv.set(50, Some(stack(&w, "coal", 3)));
    aim(&mut ui, &d, &mut p, Region::Upgrade, 0);
    press(&mut ui, &d, &mut p, Button::Left, true);
    assert_eq!(p.capacity(&w.items), 45);
    assert_eq!(p.inv.count(w.items.id("coal").unwrap()), 3);
    ui.event(&UiEvent::Move { x: 0.0, y: 0.0 }, &d, &mut p, None);
    ui.event(&UiEvent::Move { x: 0.0, y: 0.0 }, &d, &mut p, None);
    assert_eq!(count(&ui, Region::Player), 45);
}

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
