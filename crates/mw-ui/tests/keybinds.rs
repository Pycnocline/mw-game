use mw_items::PlayerInv;
use mw_ui::{
    function_hint, key_label, Action, Button, Data, DrawCmd, DrawList, Key, KeyBinds, Settings, Ui,
    UiEvent,
};
mod common;
use common::*;

#[test]
fn defaults_rebinding_swaps_conflicts_and_old_files_still_load() {
    let mut k = KeyBinds::default();
    assert_eq!(k.key(Action::Forward), "KeyW");
    assert_eq!(k.action_of("F6"), Some(Action::ProbePanel));
    // 绑到空闲键：只改这一个。
    assert_eq!(k.rebind(Action::Forward, "ArrowUp"), None);
    assert_eq!(k.action_of("KeyW"), None);
    // 绑到别人的键：两者互换。
    assert_eq!(k.rebind(Action::Back, "ArrowUp"), Some(Action::Forward));
    assert_eq!(k.key(Action::Forward), "KeyS");
    assert_eq!(k.key(Action::Back), "ArrowUp");
    k.reset();
    assert_eq!(k, KeyBinds::default());
    // 旧设置文件没有按键字段；字段被改坏时回落默认。
    let s: Settings = serde_json::from_str(r#"{"fov":80.0}"#).unwrap();
    assert_eq!(s.keys.key(Action::LookPanel), "F7");
    let bad: KeyBinds = serde_json::from_str(r#"{"keys":["KeyZ"]}"#).unwrap();
    assert_eq!(bad.key(Action::Jump), "Space");
    assert_eq!(key_label("KeyE"), "E");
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
    let at = center(&list, "按键设置…");
    click(&mut ui, &mut p, (at.0, at.1 + 8.0));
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
