//! 常驻查询栏：背包旁能搜索、选物品、看配方，窄窗口不显示。
use mw_items::PlayerInv;
use mw_ui::lookup_dock::{place, DOCK_MIN, DOCK_WIDTH};
use mw_ui::{Button, Data, DrawCmd, DrawList, Key, Settings, Ui, UiAction, UiEvent};
mod common;
use common::*;

const WIDE: (f32, f32) = (1100.0, 540.0);

fn mv(ui: &mut Ui, d: &Data, p: &mut PlayerInv, x: f32, y: f32) {
    ui.event(&UiEvent::Move { x, y }, d, p, None);
}

#[test]
fn window_moves_left_then_dock_narrows() {
    let panel = |screen: f32, w: f32| mw_ui::Rect::new((screen - w) / 2.0, 20.0, w, 300.0);
    // 够宽：窗口不动。
    let p = place(WIDE, panel(WIDE.0, 400.0)).unwrap();
    assert_eq!((p.rect.w, p.shift), (DOCK_WIDTH, 0.0));
    // 右侧不够：窗口左移，查询栏保持常规宽度且不重叠。
    let p = place((960.0, 540.0), panel(960.0, 615.0)).unwrap();
    assert!(p.shift < 0.0 && p.rect.w == DOCK_WIDTH);
    assert!(panel(960.0, 615.0).right() + p.shift <= p.rect.x);
    assert!(panel(960.0, 615.0).x + p.shift >= 0.0);
    // 左移到底仍不够：缩窄。
    let p = place((820.0, 540.0), panel(820.0, 615.0)).unwrap();
    assert!(p.rect.w < DOCK_WIDTH && p.rect.w >= DOCK_MIN);
    // 实在放不下才不显示。
    assert!(place(SIZE, panel(SIZE.0, 615.0)).is_none());
}

#[test]
fn shifted_window_still_takes_clicks_where_it_is_drawn() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let size = (820.0, 540.0);
    let (mut ui, mut p) = (Ui::new(size, Settings::default()), PlayerInv::new());
    ui.enable_recipes();
    p.inv.set(0, Some(stack(&w, "iron_ingot", 4)));
    ui.open_inventory(false);
    assert!(ui.dock_rect().is_some());
    let iron = w.items.id("iron_ingot").unwrap();
    let mut list = DrawList::default();
    ui.draw_screen(&d, &p, None, &mut list);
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
    let press = UiEvent::Press {
        button: Button::Left,
        shift: false,
    };
    ui.event(&press, &d, &mut p, None);
    assert_eq!(p.cursor.0.map(|s| s.item), Some(iron));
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

#[test]
fn fill_button_places_recipe_through_recorded_slot_clicks() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(WIDE, Settings::default()), PlayerInv::new());
    ui.enable_recipes();
    p.inv.set(0, Some(stack(&w, "iron_ingot", 3)));
    p.inv.set(1, Some(stack(&w, "iron_ingot", 3)));
    ui.open_inventory(true);
    let gear = w.items.id("gear").unwrap();
    ui.dock_mut()
        .show(gear, mw_ui::lookup_dock::DockMode::HowToMake);
    let mut list = DrawList::default();
    ui.draw_screen(&d, &p, None, &mut list);
    let at = list
        .cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text { x, y, text, .. } if text == "摆进合成格" => Some((*x, *y)),
            _ => None,
        })
        .unwrap();
    mv(&mut ui, &d, &mut p, at.0, at.1 + 2.0);
    let press = UiEvent::Press {
        button: Button::Left,
        shift: false,
    };
    ui.event(&press, &d, &mut p, None);
    // 铁齿轮用四枚铁锭：第一堆 3 枚用完，再从第二堆取 1 枚，剩下的放回。
    assert_eq!(p.grid.count(w.items.id("iron_ingot").unwrap()), 4);
    assert_eq!(p.inv.count(w.items.id("iron_ingot").unwrap()), 2);
    assert!(p.cursor.0.is_none());
    assert!(!ui.take_slot_ops().is_empty());
}

#[test]
fn card_follows_inventory_and_recipe_scope_after_caching() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(WIDE, Settings::default()), PlayerInv::new());
    ui.enable_recipes();
    ui.open_inventory(true);
    let gear = w.items.id("gear").unwrap();
    ui.dock_mut()
        .show(gear, mw_ui::lookup_dock::DockMode::HowToMake);
    let draw = |ui: &Ui, p: &PlayerInv| {
        let mut list = DrawList::default();
        ui.draw_screen(&d, p, None, &mut list);
        list.texts().map(str::to_owned).collect::<Vec<_>>()
    };
    // 同一状态画两次结果一致，背包变了卡片跟着变。
    assert_eq!(draw(&ui, &p), draw(&ui, &p));
    assert!(draw(&ui, &p).iter().any(|t| t == "缺少材料"));
    p.inv.set(0, Some(stack(&w, "iron_ingot", 4)));
    assert!(draw(&ui, &p).iter().any(|t| t == "材料齐全"));
}

#[test]
fn machine_tier_power_and_fluid_recipes_show_in_dock() {
    use mw_items::{FluidRecipe, StationBook};
    use mw_ui::lookup_dock::DockMode;
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(WIDE, Settings::default()), PlayerInv::new());
    ui.enable_recipes();
    let mut book = StationBook::default();
    book.add_station("electrolyzer", 2);
    book.add_fluid(FluidRecipe {
        station: "electrolyzer".into(),
        fluids_in: vec![("water".into(), 100)],
        fluids_out: vec![("hydrogen".into(), 66)],
        time_ms: 2000,
        energy: 30,
        ..Default::default()
    });
    ui.set_station_book(book);
    ui.open_inventory(true);
    let gear = w.items.id("gear").unwrap();
    ui.dock_mut().show(gear, DockMode::Fluids);
    let texts = |ui: &Ui, p: &PlayerInv| {
        let mut list = DrawList::default();
        ui.draw_screen(&d, p, None, &mut list);
        list.texts().map(str::to_owned).collect::<Vec<_>>()
    };
    // 齿轮不参与任何流体配方。
    assert!(texts(&ui, &p).iter().any(|t| t == "没有相关配方"));
    // 点流体页签清掉物品筛选。
    let at = texts_at(&ui, &d, &p, "流体");
    mv(&mut ui, &d, &mut p, at.0, at.1 + 2.0);
    let press = UiEvent::Press {
        button: Button::Left,
        shift: false,
    };
    ui.event(&press, &d, &mut p, None);
    let shown = texts(&ui, &p);
    for want in [
        "水 100 毫升",
        "氢气 66 毫升",
        "耗时 2.0 秒　能量 30　功率 15/秒",
    ] {
        assert!(shown.iter().any(|t| t == want), "{want} {shown:?}");
    }
    assert!(shown.iter().any(|t| t.ends_with("（2 级起）")));
}

fn texts_at(ui: &Ui, d: &Data, p: &PlayerInv, label: &str) -> (f32, f32) {
    let mut list = DrawList::default();
    ui.draw_screen(d, p, None, &mut list);
    list.cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, *y)),
            _ => None,
        })
        .unwrap()
}
