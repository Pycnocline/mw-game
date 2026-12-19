//! 集成测试：旧设置兼容、可达性设置页、手柄改键页、网格焦点框、锁存重置与手柄适配器状态机。

use mw_items::PlayerInv;
use mw_ui::keybinds::accessibility::{Accessibility, HoldMode, LatchSlot, LatchState};
use mw_ui::keybinds::gamepad::{GridFocus, NavDir, PadBinds, PadButton};
use mw_ui::keybinds::pad_adapter::{InputPromptMode, PadAdapter, PadState};
use mw_ui::menu::{Menu, Page};
use mw_ui::settings::Field;
use mw_ui::{
    draw_focus_ring, nav_grid, Action, Button, Data, DrawCmd, DrawList, Key, KeyBinds, Rect,
    Settings, Ui, UiAction, UiEvent,
};
mod common;
use common::*;

fn find_text(list: &DrawList, label: &str) -> Option<(f32, f32)> {
    list.cmds.iter().find_map(|c| match c {
        DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, *y)),
        _ => None,
    })
}

fn click_text(ui: &mut Ui, d: &Data, p: &mut PlayerInv, label: &str) -> Vec<UiAction> {
    let mut list = DrawList::default();
    ui.draw(d, p, None, &mut list);
    let (x, y) = find_text(&list, label).unwrap_or_else(|| panic!("缺少文字：{label}"));
    ui.event(&UiEvent::Move { x, y: y + 6.0 }, d, p, None);
    let out = press(ui, d, p, Button::Left, false);
    release(ui, d, p, Button::Left);
    out
}

#[test]
fn legacy_settings_json_defaults_pad_binds_and_accessibility() {
    let empty = Settings::from_json("{}").unwrap();
    assert_eq!(empty.pad_binds, PadBinds::default_binds());
    assert_eq!(empty.accessibility, Accessibility::default());

    let partial = Settings::from_json(r#"{"master_volume": 0.5}"#).unwrap();
    assert!((partial.master_volume - 0.5).abs() < 1e-6);
    assert_eq!(partial.pad_binds, PadBinds::default_binds());
    assert_eq!(partial.accessibility, Accessibility::default());

    let clamped =
        Settings::from_json(r#"{"accessibility":{"stick_deadzone":9.0,"trigger_threshold":-1.0}}"#)
            .unwrap();
    assert!((clamped.accessibility.stick_deadzone - 0.5).abs() < 1e-6);
    assert!((clamped.accessibility.trigger_threshold - 0.1).abs() < 1e-6);

    let round = Settings::from_json(&clamped.to_json()).unwrap();
    assert_eq!(round, clamped);
}

#[test]
fn settings_page_accessibility_controls_toggle_slide_and_focus_ring() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
    click_text(&mut ui, &d, &mut p, "设置");
    click_text(&mut ui, &d, &mut p, "可达性");

    let changed = click_text(&mut ui, &d, &mut p, "潜行模式");
    assert!(changed
        .iter()
        .any(|a| matches!(a, UiAction::SettingsChanged(_))));
    assert_eq!(ui.settings.accessibility.sneak_mode, HoldMode::Toggle);

    let mut list = DrawList::default();
    ui.draw(&d, &p, None, &mut list);
    let dz_pos = find_text(&list, "摇杆死区").unwrap();
    // 拖到滑块右端应收敛到最大死区 0.5。
    ui.event(
        &UiEvent::Move {
            x: dz_pos.0 + 234.0,
            y: dz_pos.1 + 20.0,
        },
        &d,
        &mut p,
        None,
    );
    press(&mut ui, &d, &mut p, Button::Left, false);
    release(&mut ui, &d, &mut p, Button::Left);
    assert!((ui.settings.accessibility.stick_deadzone - 0.5).abs() < 1e-6);

    // 方向键导航应绘制焦点高亮框且不越界。
    ui.event(&UiEvent::Key(Key::Down), &d, &mut p, None);
    let mut focused = DrawList::default();
    ui.draw(&d, &p, None, &mut focused);
    let frames = focused
        .cmds
        .iter()
        .filter(|c| matches!(c, DrawCmd::Frame { .. }))
        .count();
    assert!(frames >= 2);
    ui.event(&UiEvent::Key(Key::Enter), &d, &mut p, None);
    assert!(ui.settings.accessibility.invert_mouse_y);

    // 验证 Field 读写往返。
    let mut s = Settings::default();
    s.set_fraction(Field::TriggerThreshold, 1.0);
    assert!((s.accessibility.trigger_threshold - 0.95).abs() < 1e-6);
    assert_eq!(s.value_text(Field::TriggerThreshold), "0.95");
}

#[test]
fn pad_binds_page_swaps_conflicts_and_resets_default() {
    let mut menu = Menu::new(SIZE, Settings::default());
    menu.page = Page::Settings;
    let mut list = DrawList::default();
    menu.draw(&mut list);
    let (op_x, op_y) = find_text(&list, "操作").unwrap();
    menu.event(&UiEvent::Move {
        x: op_x,
        y: op_y + 6.0,
    });
    menu.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    menu.event(&UiEvent::Release {
        button: Button::Left,
    });

    let mut list = DrawList::default();
    menu.draw(&mut list);
    let (pb_x, pb_y) = find_text(&list, "手柄按键…").unwrap();
    menu.event(&UiEvent::Move {
        x: pb_x,
        y: pb_y + 6.0,
    });
    menu.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    menu.event(&UiEvent::Release {
        button: Button::Left,
    });
    assert_eq!(menu.page, Page::PadBinds);

    let mut list = DrawList::default();
    menu.draw(&mut list);
    let (jx, jy) = find_text(&list, "跳跃 / 飞行上升").unwrap();
    menu.event(&UiEvent::Move { x: jx, y: jy + 4.0 });
    menu.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    assert!(menu.listening_pad());
    menu.bind_pad(PadButton::East);
    assert!(!menu.listening_pad());
    assert_eq!(
        menu.settings.pad_binds.button_of(Action::Jump),
        Some(PadButton::East)
    );
    assert_eq!(
        menu.settings.pad_binds.button_of(Action::Sneak),
        Some(PadButton::South)
    );

    let mut list = DrawList::default();
    menu.draw(&mut list);
    let (rx, ry) = find_text(&list, "恢复默认").unwrap();
    menu.event(&UiEvent::Move { x: rx, y: ry + 4.0 });
    menu.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    assert_eq!(menu.settings.pad_binds, PadBinds::default_binds());
}

#[test]
fn nav_grid_helper_and_focus_ring_drawing() {
    let mut focus = GridFocus::new(2, 4, true);
    assert_eq!(nav_grid(&mut focus, 3, 5, true, NavDir::Right), 1);
    assert_eq!(nav_grid(&mut focus, 3, 5, true, NavDir::Down), 4);
    assert_eq!(nav_grid(&mut focus, 3, 5, true, NavDir::Down), 1);

    let rect = Rect::new(10.0, 20.0, 40.0, 30.0);
    let mut list = DrawList::default();
    draw_focus_ring(&mut list, rect);
    assert_eq!(list.cmds.len(), 2);
    for cmd in &list.cmds {
        let DrawCmd::Frame { rect: r, .. } = cmd else {
            panic!("焦点框应由 Frame 命令组成");
        };
        assert!(r.x >= rect.x && r.y >= rect.y);
        assert!(r.right() <= rect.right() && r.bottom() <= rect.bottom());
    }
}

#[test]
fn latch_state_resets_on_pause_or_focus_loss() {
    let cfg = Accessibility {
        sneak_mode: HoldMode::Toggle,
        sprint_mode: HoldMode::Toggle,
        toggle_attack: true,
        toggle_use: true,
        ..Accessibility::default()
    };
    let mut latch = LatchState::default();
    assert!(latch.update(&cfg, true, true, LatchSlot::Sneak));
    assert!(latch.update(&cfg, true, true, LatchSlot::Sprint));
    assert!(latch.update(&cfg, true, true, LatchSlot::Attack));
    assert!(latch.update(&cfg, true, true, LatchSlot::Use));
    latch.reset();
    assert_eq!(latch, LatchState::default());
    assert!(!latch.update(&cfg, false, false, LatchSlot::Sneak));
    assert!(!latch.update(&cfg, false, false, LatchSlot::Attack));
}

#[test]
fn pad_adapter_deadzone_invert_hysteresis_hotplug_and_prompt_mode() {
    let mut adapter = PadAdapter::new()
        .with_hysteresis(0.08)
        .with_look_speed(100.0);
    let mut cfg = Accessibility {
        stick_deadzone: 0.2,
        trigger_threshold: 0.4,
        invert_pad_y: false,
        ..Accessibility::default()
    };
    assert_eq!(adapter.prompt_mode, InputPromptMode::KeyboardMouse);

    // 死区内：不产生视角增量也不切换提示模式。
    let mut raw = PadState {
        connected: true,
        right_stick: (0.1, 0.1),
        ..PadState::default()
    };
    let f = adapter.update(&raw, &cfg, 0.5);
    assert_eq!(f.look_delta, (0.0, 0.0));
    assert_eq!(adapter.prompt_mode, InputPromptMode::KeyboardMouse);

    // 超出死区并开启垂直反转：切换到手柄提示并翻转 Y。
    raw.right_stick = (0.0, 1.0);
    cfg.invert_pad_y = true;
    let f = adapter.update(&raw, &cfg, 0.5);
    assert!((f.look_delta.0).abs() < 1e-5);
    assert!((f.look_delta.1 + 50.0).abs() < 1e-4);
    assert_eq!(adapter.prompt_mode, InputPromptMode::Gamepad);
    let label = adapter.prompt_mode.action_label(
        Action::Jump,
        &KeyBinds::default(),
        &PadBinds::default_binds(),
    );
    assert_eq!(label, "南面键");

    // 扳机滞回：0.40 触发，回落到 0.35 保持按下，跌到 0.32 才松开。
    raw.right_stick = (0.0, 0.0);
    raw.right_trigger = 0.40;
    let f1 = adapter.update(&raw, &cfg, 0.016);
    assert!(f1.pressed.contains(&PadButton::RightTrigger));
    raw.right_trigger = 0.35;
    let f2 = adapter.update(&raw, &cfg, 0.016);
    assert!(f2.held.contains(&PadButton::RightTrigger));
    assert!(f2.released.is_empty());
    raw.right_trigger = 0.32;
    let f3 = adapter.update(&raw, &cfg, 0.016);
    assert!(f3.released.contains(&PadButton::RightTrigger));
    assert!(f3.held.is_empty());

    // 肩键循环快捷栏、开始键暂停、键鼠输入切回键鼠提示。
    raw.set_button(PadButton::RightBumper, true);
    raw.set_button(PadButton::Start, true);
    let f4 = adapter.update(&raw, &cfg, 0.016);
    assert_eq!(f4.hotbar_step, 1);
    assert!(f4.pause_pressed);
    adapter.notify_keyboard_mouse();
    assert_eq!(adapter.prompt_mode, InputPromptMode::KeyboardMouse);

    // 热插拔断开：返回 disconnected 并清空按住状态；重连时不再遗留旧按键。
    let f_disc = adapter.update(&PadState::default(), &cfg, 0.016);
    assert!(f_disc.disconnected);
    assert!(!adapter.is_connected());
    let f_recon = adapter.update(&raw, &cfg, 0.016);
    assert!(!f_recon.disconnected);
    assert!(f_recon.pressed.contains(&PadButton::Start));
}
