//! 轮盘、交互菜单、动作搜索。

use mw_items::PlayerInv;
use mw_ui::{Action, Button, Data, Key, Screen, Settings, Ui, UiAction, UiEvent};
mod common;
use common::*;

fn run(id: Action) -> Vec<UiAction> {
    vec![UiAction::Closed, UiAction::RunAction(id.id())]
}

fn send(ui: &mut Ui, ev: UiEvent) -> Vec<UiAction> {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    ui.event(&ev, &d, &mut PlayerInv::new(), None)
}

/// 指向轮盘第几格：从正上方起顺时针。
fn aim(ui: &mut Ui, slot: usize) {
    let angle = slot as f32 / 8.0 * std::f32::consts::TAU;
    let (x, y) = (
        SIZE.0 / 2.0 + angle.sin() * 80.0,
        SIZE.1 / 2.0 - angle.cos() * 80.0,
    );
    send(ui, UiEvent::Move { x, y });
}

#[test]
fn releasing_the_wheel_runs_the_aimed_slot_or_just_closes() {
    let mut ui = Ui::new(SIZE, Settings::default());
    ui.open_wheel();
    assert_eq!(ui.release_wheel(), vec![UiAction::Closed]);
    ui.open_wheel();
    aim(&mut ui, 2);
    assert_eq!(ui.release_wheel(), run(Action::Map));
    assert!(matches!(ui.screen, Screen::Hud));
    // 翻到第二页。
    ui.open_wheel();
    send(&mut ui, UiEvent::Scroll(1));
    aim(&mut ui, 0);
    assert_eq!(ui.release_wheel(), run(Action::SwapHands));
    assert!(ui.release_wheel().is_empty());
}

#[test]
fn dragging_swaps_slots_and_the_layout_is_kept_in_settings() {
    let mut ui = Ui::new(SIZE, Settings::default());
    ui.open_wheel();
    aim(&mut ui, 0);
    let left = Button::Left;
    send(
        &mut ui,
        UiEvent::Press {
            button: left,
            shift: false,
        },
    );
    aim(&mut ui, 2);
    send(&mut ui, UiEvent::Release { button: left });
    assert_eq!(ui.settings.wheel[0], Action::Map.id());
    assert_eq!(ui.settings.wheel[2], Action::Inventory.id());
    let again = Settings::from_json(&ui.settings.to_json()).unwrap();
    assert_eq!(again.wheel, ui.settings.wheel);
}

#[test]
fn right_click_assigns_an_action_to_a_slot() {
    let mut ui = Ui::new(SIZE, Settings::default());
    ui.open_wheel();
    aim(&mut ui, 1);
    send(
        &mut ui,
        UiEvent::Press {
            button: Button::Right,
            shift: false,
        },
    );
    // 挑动作时松开轮盘键不关页面。
    assert!(ui.release_wheel().is_empty());
    for c in "截图".chars() {
        send(&mut ui, UiEvent::Char(c));
    }
    let out = send(&mut ui, UiEvent::Key(Key::Enter));
    assert!(out.contains(&UiAction::Closed));
    assert_eq!(ui.settings.wheel[1], Action::Screenshot.id());
}

#[test]
fn palette_search_runs_the_match_and_menu_takes_number_keys() {
    let mut ui = Ui::new(SIZE, Settings::default());
    ui.open_palette();
    for c in "地图".chars() {
        send(&mut ui, UiEvent::Char(c));
    }
    assert_eq!(send(&mut ui, UiEvent::Key(Key::Enter)), run(Action::Map));

    let entries = vec![
        mw_ui::interact_entry(Action::Use, "key.interact.use"),
        mw_ui::interact_entry(Action::PickBlock, "key.interact.pick"),
    ];
    ui.open_interact("熔炉".into(), entries);
    let out = send(&mut ui, UiEvent::Key(Key::Number(2)));
    assert_eq!(out, run(Action::PickBlock));
}
