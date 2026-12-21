use mw_items::PlayerInv;
use mw_ui::{
    function_hint, key_label, Action, Button, Data, DrawCmd, DrawList, Key, KeyBinds, Settings, Ui,
    UiEvent,
};
mod common;
use common::*;

#[test]
fn defaults_rebinding_conflicts_unbinding_and_save_format() {
    let mut k = KeyBinds::default();
    assert_eq!(k.key(Action::Forward), "KeyW");
    assert_eq!(k.action_of("F6"), Some(Action::ProbePanel));
    assert_eq!(k.rebind(Action::Forward, "ArrowUp"), None);
    assert_eq!(k.action_of("KeyW"), None);
    // 撞键不互换：两个都留着，报出被撞的那个。
    assert_eq!(k.rebind(Action::Back, "ArrowUp"), Some(Action::Forward));
    assert_eq!(k.key(Action::Forward), "ArrowUp");
    assert_eq!(k.key(Action::Back), "ArrowUp");
    // 设置文件只存改过的键。
    let json = serde_json::to_value(&k).unwrap();
    assert_eq!(json["overrides"].as_object().unwrap().len(), 2);
    let again: KeyBinds = serde_json::from_value(json).unwrap();
    assert_eq!(again, k);
    k.keymap_mut().unbind(&Action::Jump.id());
    assert_eq!(k.key(Action::Jump), "");
    k.reset();
    assert_eq!(k, KeyBinds::default());
    let s: Settings = serde_json::from_str(r#"{"fov":80.0}"#).unwrap();
    assert_eq!(s.keys.key(Action::LookPanel), "F7");
    // 鼠标键、组合键与功能键的显示。
    assert_eq!(key_label("MouseMiddle"), "鼠标中键");
    assert_eq!(key_label("Ctrl+Shift+KeyG"), "Ctrl+Shift+G");
    assert_eq!(key_label(""), "未绑定");
    assert_eq!(key_label("Slash"), "/");
    assert_eq!(key_label("ShiftLeft"), "左Shift");
    assert_eq!(function_hint(&k), "F1 HUD · F3 调试 · F6 探针 · F7 信息");
}

fn center(list: &DrawList, label: &str) -> (f32, f32) {
    list.cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, *y)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("缺少 {label}"))
}

#[test]
fn keys_page_rebinds_a_function_key_and_saves_it_in_settings() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    let click = |ui: &mut Ui, p: &mut PlayerInv, at: (f32, f32)| {
        ui.event(&UiEvent::Move { x: at.0, y: at.1 }, &d, p, None);
        ui.event(
            &UiEvent::Press {
                button: Button::Left,
                shift: false,
            },
            &d,
            p,
            None,
        );
        ui.event(
            &UiEvent::Release {
                button: Button::Left,
            },
            &d,
            p,
            None,
        );
    };
    ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
    let mut list = DrawList::default();
    ui.draw(&d, &p, None, &mut list);
    assert!(
        list.texts().any(|t| t.contains("F6 探针")),
        "暂停菜单有功能键提示"
    );
    let at = center(&list, "设置");
    click(&mut ui, &mut p, (at.0, at.1 + 8.0));
    list = DrawList::default();
    ui.draw(&d, &p, None, &mut list);
    let at = center(&list, "操作");
    click(&mut ui, &mut p, (at.0, at.1 + 8.0));
    list = DrawList::default();
    ui.draw(&d, &p, None, &mut list);
    let at = center(&list, "按键设置…");
    click(&mut ui, &mut p, (at.0, at.1 + 8.0));
    list = DrawList::default();
    ui.draw(&d, &p, None, &mut list);
    // 用搜索框把列表缩到一行。
    let at = center(&list, "搜索动作");
    click(&mut ui, &mut p, (at.0, at.1 + 6.0));
    assert!(ui.keys_typing());
    for c in "探针".chars() {
        ui.event(&UiEvent::Char(c), &d, &mut p, None);
    }
    list = DrawList::default();
    ui.draw(&d, &p, None, &mut list);
    let row = center(&list, "探针面板");
    // 行文字在行左侧，点击行中间。
    click(&mut ui, &mut p, (row.0 + 60.0, row.1 + 6.0));
    assert!(ui.listening_key());
    ui.bind_key("F9");
    assert!(!ui.listening_key());
    assert_eq!(ui.settings.keys.key(Action::ProbePanel), "F9");
    assert_eq!(ui.settings.keys.action_of("F6"), None);
    // 等新键时 Esc 只取消，不退出页面。
    click(&mut ui, &mut p, (row.0 + 60.0, row.1 + 6.0));
    assert!(ui.listening_key());
    ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
    assert!(!ui.listening_key());
    list = DrawList::default();
    ui.draw(&d, &p, None, &mut list);
    assert!(list.texts().any(|t| t == "恢复默认"), "仍在按键页");
    let at = center(&list, "恢复默认");
    click(&mut ui, &mut p, (at.0, at.1 + 8.0));
    assert_eq!(ui.settings.keys, KeyBinds::default());
}

#[test]
fn a_mouse_button_can_be_bound_and_a_taken_one_is_reported() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    let press = |ui: &mut Ui, p: &mut PlayerInv, at: (f32, f32), b: Button| {
        ui.event(&UiEvent::Move { x: at.0, y: at.1 }, &d, p, None);
        ui.event(
            &UiEvent::Press {
                button: b,
                shift: false,
            },
            &d,
            p,
            None,
        );
        ui.event(&UiEvent::Release { button: b }, &d, p, None);
    };
    let draw = |ui: &Ui, p: &PlayerInv| {
        let mut l = DrawList::default();
        ui.draw(&d, p, None, &mut l);
        l
    };
    ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
    let at = center(&draw(&ui, &p), "设置");
    press(&mut ui, &mut p, (at.0, at.1 + 8.0), Button::Left);
    let at = center(&draw(&ui, &p), "操作");
    press(&mut ui, &mut p, (at.0, at.1 + 8.0), Button::Left);
    let at = center(&draw(&ui, &p), "按键设置…");
    press(&mut ui, &mut p, (at.0, at.1 + 8.0), Button::Left);
    let at = center(&draw(&ui, &p), "搜索动作");
    press(&mut ui, &mut p, (at.0, at.1 + 6.0), Button::Left);
    for c in "攻击".chars() {
        ui.event(&UiEvent::Char(c), &d, &mut p, None);
    }
    let row = center(&draw(&ui, &p), "攻击 / 挖掘");
    press(&mut ui, &mut p, (row.0 + 60.0, row.1 + 6.0), Button::Left);
    assert!(ui.listening_key());
    press(&mut ui, &mut p, (0.0, 0.0), Button::Middle);
    assert_eq!(ui.settings.keys.key(Action::Attack), "MouseMiddle");
    // 鼠标键被占用时两边都留着，页面标红。
    let mut k = KeyBinds::default();
    assert_eq!(k.rebind(Action::Attack, "MouseRight"), Some(Action::Use));
    assert_eq!(k.key(Action::Use), "MouseRight");
}
