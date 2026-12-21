//! 常驻查询栏：背包旁能搜索、选物品、看配方，窄窗口不显示。
use mw_items::PlayerInv;
use mw_ui::lookup_dock::{dock_rect, DOCK_WIDTH};
use mw_ui::{Button, Data, DrawCmd, DrawList, Key, Settings, Ui, UiAction, UiEvent};
mod common;
use common::*;

const WIDE: (f32, f32) = (1100.0, 540.0);

fn mv(ui: &mut Ui, d: &Data, p: &mut PlayerInv, x: f32, y: f32) {
    ui.event(&UiEvent::Move { x, y }, d, p, None);
}

#[test]
fn dock_only_where_it_fits() {
    let panel = |w: f32| mw_ui::Rect::new((w - 400.0) / 2.0, 20.0, 400.0, 300.0);
    assert!(dock_rect(SIZE, panel(SIZE.0)).is_none());
    let r = dock_rect(WIDE, panel(WIDE.0)).expect("宽窗口应有查询栏");
    assert_eq!(r.w, DOCK_WIDTH);
    assert!(r.right() <= WIDE.0);
}

#[test]
fn dock_searches_and_shows_recipe_beside_inventory() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(WIDE, Settings::default()), PlayerInv::new());
    ui.enable_recipes();
    ui.open_inventory(true);
    let rect = ui.dock_rect().unwrap();
    // 点搜索框，打字不会让背包关闭。
    mv(&mut ui, &d, &mut p, rect.x + 20.0, rect.y + 38.0);
    ui.event(
        &UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        &d,
        &mut p,
        None,
    );
    assert!(ui.dock_typing());
    for c in "齿轮".chars() {
        ui.event(&UiEvent::Char(c), &d, &mut p, None);
    }
    // 第一格是命中的物品，左键看怎么做。
    mv(&mut ui, &d, &mut p, rect.x + 30.0, rect.y + 70.0);
    ui.event(
        &UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        &d,
        &mut p,
        None,
    );
    let mut list = DrawList::default();
    ui.draw(&d, &p, None, &mut list);
    assert!(list.texts().any(|t| t == "齿轮"));
    assert!(
        list.texts().any(|t| t == "缺少材料"),
        "{:?}",
        list.texts().collect::<Vec<_>>()
    );
    assert!(ui.wants_pointer());
    // 点在查询栏上不会落进背包的光标。
    assert!(p.cursor.0.is_none());
}

#[test]
fn dock_hidden_without_recipe_panel() {
    let mut ui = Ui::new(WIDE, Settings::default());
    ui.open_inventory(false);
    assert!(ui.dock_rect().is_none());
}

#[test]
fn hover_key_looks_up_slot_item_and_shift_click_bookmarks() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(WIDE, Settings::default()), PlayerInv::new());
    ui.enable_recipes();
    p.inv.set(0, Some(stack(&w, "iron_ingot", 4)));
    ui.open_inventory(true);
    // 找到背包里铁锭图标的位置。
    let mut list = DrawList::default();
    ui.draw_screen(&d, &p, None, &mut list);
    let iron = w.items.id("iron_ingot").unwrap();
    let dock = ui.dock_rect().unwrap();
    let at = list
        .cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Item { rect, item, .. } if *item == iron && rect.x < dock.x => Some(*rect),
            _ => None,
        })
        .unwrap();
    mv(&mut ui, &d, &mut p, at.x + 2.0, at.y + 2.0);
    ui.event(&UiEvent::Key(Key::Recipes), &d, &mut p, None);
    let mut list = DrawList::default();
    ui.draw_screen(&d, &p, None, &mut list);
    assert!(list.texts().any(|t| t == "铁锭"));
    // Shift 点第一格收藏，动作带回新设置。
    mv(&mut ui, &d, &mut p, dock.x + 30.0, dock.y + 70.0);
    let press = UiEvent::Press {
        button: Button::Left,
        shift: true,
    };
    let actions = ui.event(&press, &d, &mut p, None);
    assert!(matches!(&actions[..], [UiAction::SettingsChanged(s)] if s.bookmarks.len() == 1));
    ui.event(&press, &d, &mut p, None);
    assert!(ui.settings.bookmarks.is_empty());
}
