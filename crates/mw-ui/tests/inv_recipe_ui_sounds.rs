//! 背包、创造、配方窗口、查询栏与快捷弹出页的 `UiSound` 语义事件回归测试。

use mw_items::{Category, PlayerInv};
use mw_ui::creative_screen::CreativeScreen;
use mw_ui::inventory_screen::InventoryScreen;
use mw_ui::lookup_dock::{place, LookupDock};
use mw_ui::quick::{QuickEntry, QuickScreen};
use mw_ui::recipe_view::RecipeScreen;
use mw_ui::{Button, Data, DrawList, Key, UiEvent, UiSound};

mod common;
use common::*;

const WIDE: (f32, f32) = (1100.0, 540.0);

#[test]
fn inventory_nav_lock_toggle_and_redraw_emit_clean_sounds() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let mut p = PlayerInv::new();
    let mut inv = InventoryScreen::new(SIZE, 2);
    assert!(inv.take_sounds().is_empty());

    inv.event(&UiEvent::Key(Key::Right), &d, &mut p);
    assert_eq!(inv.take_sounds(), vec![UiSound::Tick]);

    let slot0 = inv.panel.slots[0].0;
    inv.event(
        &UiEvent::Move {
            x: slot0.x + 4.0,
            y: slot0.y + 4.0,
        },
        &d,
        &mut p,
    );
    assert!(inv.take_sounds().is_empty(), "悬停不应发声");

    inv.event(
        &UiEvent::Press {
            button: Button::Middle,
            shift: false,
        },
        &d,
        &mut p,
    );
    assert_eq!(inv.take_sounds(), vec![UiSound::Toggle(true)]);

    inv.event(
        &UiEvent::Release {
            button: Button::Middle,
        },
        &d,
        &mut p,
    );
    assert!(inv.take_sounds().is_empty(), "松开不应发声");

    inv.event(
        &UiEvent::Press {
            button: Button::Middle,
            shift: false,
        },
        &d,
        &mut p,
    );
    assert_eq!(inv.take_sounds(), vec![UiSound::Toggle(false)]);

    inv.draw(&d, &p, &mut DrawList::default());
    assert!(inv.take_sounds().is_empty(), "重绘不应发声");

    inv.event(&UiEvent::Key(Key::Escape), &d, &mut p);
    assert_eq!(inv.take_sounds(), vec![UiSound::Back]);
}

#[test]
fn creative_tabs_search_and_scroll_emit_quantized_sounds() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let mut p = PlayerInv::new();
    let mut s = CreativeScreen::with_tabs(
        SIZE,
        &w.items,
        &[
            ("ui.creative.tab.all".into(), None),
            ("ui.creative.tab.device".into(), Some(Category::Device)),
            ("ui.creative.tab.bag".into(), None),
        ],
    );
    let t1 = s.tab_rect(1);
    s.event(
        &UiEvent::Move {
            x: t1.x + 4.0,
            y: t1.y + 4.0,
        },
        &d,
        &mut p,
    );
    assert!(s.take_sounds().is_empty());

    s.event(
        &UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        &d,
        &mut p,
    );
    assert_eq!(s.take_sounds(), vec![UiSound::Tab]);

    s.event(
        &UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        &d,
        &mut p,
    );
    assert!(s.take_sounds().is_empty(), "重复点击当前页签不应发声");

    s.event(&UiEvent::Scroll(1), &d, &mut p);
    let _ = s.take_sounds();
    s.event(&UiEvent::Scroll(-100), &d, &mut p);
    let _ = s.take_sounds();
    s.event(&UiEvent::Scroll(-100), &d, &mut p);
    assert!(s.take_sounds().is_empty(), "已到顶部继续滚动不应发声");

    let search = s.search_box();
    s.event(
        &UiEvent::Move {
            x: search.x + 4.0,
            y: search.y + 4.0,
        },
        &d,
        &mut p,
    );
    s.event(
        &UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        &d,
        &mut p,
    );
    assert_eq!(s.take_sounds(), vec![UiSound::Click]);

    s.event(&UiEvent::Char('a'), &d, &mut p);
    assert!(s.take_sounds().is_empty());
    s.event(&UiEvent::Key(Key::Escape), &d, &mut p);
    assert_eq!(s.take_sounds(), vec![UiSound::Click]);
    s.event(&UiEvent::Key(Key::Escape), &d, &mut p);
    assert_eq!(s.take_sounds(), vec![UiSound::Back]);

    s.draw(&d, &p, &mut DrawList::default());
    assert!(s.take_sounds().is_empty());
}

#[test]
fn recipe_view_dock_and_quick_emit_semantic_sounds() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let mut r = RecipeScreen::new(SIZE, &w.items);
    r.event(&UiEvent::Key(Key::Tab), &d);
    assert_eq!(r.take_sounds(), vec![UiSound::Tab]);
    r.event(&UiEvent::Key(Key::Escape), &d);
    assert_eq!(r.take_sounds(), vec![UiSound::Back]);
    r.draw(&d, &mw_items::Inventory::new(0), &mut DrawList::default());
    assert!(r.take_sounds().is_empty());

    let mut dock = LookupDock::default();
    let panel = mw_ui::Rect::new(200.0, 50.0, 400.0, 300.0);
    let _place = place(WIDE, panel).unwrap();
    dock.show(
        w.items.id("gear").unwrap(),
        mw_ui::lookup_dock::DockMode::HowToMake,
    );
    assert!(dock.take_sounds().is_empty());

    let entries = vec![
        QuickEntry {
            id: "a".into(),
            label: "A".into(),
            hint: String::new(),
        },
        QuickEntry {
            id: "b".into(),
            label: "B".into(),
            hint: String::new(),
        },
    ];
    let mut q = QuickScreen::menu(SIZE, "菜单".into(), entries);
    q.event(&UiEvent::Key(Key::Down));
    assert_eq!(q.take_sounds(), vec![UiSound::Tick]);
    q.event(&UiEvent::Key(Key::Down));
    assert!(q.take_sounds().is_empty(), "已在末尾不应重复发声");
    q.event(&UiEvent::Key(Key::Enter));
    assert_eq!(q.take_sounds(), vec![UiSound::Click]);
    q.draw(&mut DrawList::default());
    assert!(q.take_sounds().is_empty());
}
