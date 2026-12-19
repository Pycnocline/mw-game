//! 集成测试：背包纯手柄取物、手柄不穿透路由、提示模式切换与摇杆连发状态机。

use mw_items::PlayerInv;
use mw_ui::keybinds::accessibility::Accessibility;
use mw_ui::keybinds::gamepad::{NavDir, PadBinds, PadButton};
use mw_ui::keybinds::pad_adapter::{InputPromptMode, PadAdapter, PadState};
use mw_ui::menu::{Menu, Page};
use mw_ui::pad_nav::{move_rect_focus, route_pad_frame, PadRoute, StickNav};
use mw_ui::slots::{Region, Target};
use mw_ui::{hud_hint, Action, Data, DrawList, Key, KeyBinds, Rect, Screen, Settings, Ui, UiEvent};

mod common;
use common::*;

fn step_pad(
    adapter: &mut PadAdapter,
    stick: &mut StickNav,
    raw: &PadState,
    dt: f32,
    listening_pad: bool,
    ui_open: bool,
) -> PadRoute {
    let frame = adapter.update(raw, &Accessibility::default(), dt);
    route_pad_frame(&frame, stick, dt, listening_pad, ui_open)
}

fn send_ui_pad(
    adapter: &mut PadAdapter,
    stick: &mut StickNav,
    ui: &mut Ui,
    d: &Data,
    p: &mut PlayerInv,
    btn: PadButton,
) {
    let mut raw = PadState {
        connected: true,
        ..PadState::default()
    };
    raw.set_button(btn, true);
    let PadRoute::Ui(evs) = step_pad(adapter, stick, &raw, 0.016, false, true) else {
        panic!("背包打开时手柄输入必须转给界面");
    };
    for ev in evs {
        ui.event(&ev, d, p, None);
    }
    let released = PadState {
        connected: true,
        ..PadState::default()
    };
    let _ = step_pad(adapter, stick, &released, 0.016, false, true);
}

#[test]
fn gamepad_only_picks_and_moves_item_in_inventory() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    p.inv.set(0, Some(stack(&w, "stone", 5)));
    ui.open_inventory(false);

    let mut adapter = PadAdapter::new();
    let mut stick = StickNav::default();

    send_ui_pad(
        &mut adapter,
        &mut stick,
        &mut ui,
        &d,
        &mut p,
        PadButton::DpadRight,
    );
    send_ui_pad(
        &mut adapter,
        &mut stick,
        &mut ui,
        &d,
        &mut p,
        PadButton::South,
    );
    assert_eq!(p.cursor.0, Some(stack(&w, "stone", 5)));
    assert_eq!(p.inv.get(0), None);

    send_ui_pad(
        &mut adapter,
        &mut stick,
        &mut ui,
        &d,
        &mut p,
        PadButton::DpadRight,
    );
    send_ui_pad(
        &mut adapter,
        &mut stick,
        &mut ui,
        &d,
        &mut p,
        PadButton::South,
    );
    assert_eq!(p.cursor.0, None);
    assert_eq!(p.inv.get(1), Some(stack(&w, "stone", 5)));

    let mut list = DrawList::default();
    ui.draw(&d, &p, None, &mut list);
    let Screen::Inventory(s) = &ui.screen else {
        panic!("背包应仍处于打开状态");
    };
    assert_eq!(
        s.focus.map(|i| s.panel.slots[i].1),
        Some(Target {
            region: Region::Player,
            index: 1,
        })
    );
}

#[test]
fn pad_never_leaks_to_gameplay_while_ui_or_listening_is_active() {
    let mut adapter = PadAdapter::new();
    let mut stick = StickNav::default();
    let mut raw = PadState {
        connected: true,
        left_stick: (0.0, 1.0),
        right_stick: (1.0, 0.0),
        right_trigger: 1.0,
        ..PadState::default()
    };
    raw.set_button(PadButton::South, true);

    assert_eq!(
        step_pad(&mut adapter, &mut stick, &raw, 0.016, true, true),
        PadRoute::Bind(PadButton::South)
    );
    assert!(matches!(
        step_pad(&mut adapter, &mut stick, &raw, 0.016, false, true),
        PadRoute::Ui(_)
    ));
    assert_eq!(
        step_pad(&mut adapter, &mut stick, &raw, 0.016, false, false),
        PadRoute::Gameplay
    );
}

#[test]
fn hud_hint_switches_between_keyboard_mouse_and_gamepad_and_follows_rebinds() {
    let mut keys = KeyBinds::default();
    let mut pad = PadBinds::default_binds();
    let mut adapter = PadAdapter::new();
    let cfg = Accessibility::default();

    assert_eq!(adapter.prompt_mode, InputPromptMode::KeyboardMouse);
    let km = hud_hint(adapter.prompt_mode, &keys, &pad);
    assert!(km.contains("E 背包") && km.contains("Esc 菜单"), "{km}");

    let mut raw = PadState {
        connected: true,
        ..PadState::default()
    };
    raw.set_button(PadButton::South, true);
    adapter.update(&raw, &cfg, 0.016);
    assert_eq!(adapter.prompt_mode, InputPromptMode::Gamepad);
    let gp = hud_hint(adapter.prompt_mode, &keys, &pad);
    assert!(
        gp.contains("北面键 背包") && gp.contains("开始键 菜单"),
        "{gp}"
    );

    keys.rebind(Action::Inventory, "KeyI");
    pad.rebind(Action::Jump, PadButton::East);
    assert!(hud_hint(InputPromptMode::KeyboardMouse, &keys, &pad).contains("I 背包"));
    assert!(hud_hint(InputPromptMode::Gamepad, &keys, &pad).contains("东面键 跳跃"));

    adapter.notify_keyboard_mouse();
    assert_eq!(adapter.prompt_mode, InputPromptMode::KeyboardMouse);
}

#[test]
fn stick_nav_repeats_and_menu_blocks_nav_while_listening_pad() {
    let mut stick = StickNav::default();
    assert_eq!(stick.update((0.0, 0.2), 0.1), None);
    assert_eq!(stick.update((0.0, 0.8), 0.016), Some(NavDir::Up));
    assert_eq!(stick.update((0.0, 0.8), 0.2), None);
    assert_eq!(stick.update((0.0, 0.8), 0.2), Some(NavDir::Up));
    assert_eq!(stick.update((0.0, 0.8), 0.15), Some(NavDir::Up));
    assert_eq!(stick.update((0.0, 0.1), 0.016), None);

    let rects = [
        Rect::new(0.0, 0.0, 20.0, 20.0),
        Rect::new(30.0, 0.0, 20.0, 20.0),
        Rect::new(0.0, 30.0, 20.0, 20.0),
    ];
    assert_eq!(move_rect_focus(&rects, None, NavDir::Right, 0), Some(0));
    assert_eq!(move_rect_focus(&rects, Some(0), NavDir::Right, 0), Some(1));
    assert_eq!(move_rect_focus(&rects, Some(0), NavDir::Down, 0), Some(2));
    assert_eq!(move_rect_focus(&rects, Some(2), NavDir::Down, 0), Some(2));

    let mut menu = Menu::new(SIZE, Settings::default());
    menu.page = Page::PadBinds;
    menu.event(&UiEvent::Key(Key::Down));
    menu.event(&UiEvent::Key(Key::Enter));
    assert!(menu.listening_pad());
    menu.event(&UiEvent::Key(Key::Down));
    assert!(menu.listening_pad());
    menu.event(&UiEvent::Key(Key::Escape));
    assert!(!menu.listening_pad());
    assert_eq!(menu.page, Page::PadBinds);
}
