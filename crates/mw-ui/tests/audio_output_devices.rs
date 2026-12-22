//! 声音设置页的输出设备列表、切换动作、离线设备展示与失败提示测试。

use mw_items::PlayerInv;
use mw_ui::theme::WARN;
use mw_ui::{Button, Data, DrawCmd, DrawList, Key, Settings, Ui, UiAction, UiEvent};

fn find_text(dl: &DrawList, label: &str) -> (f32, f32) {
    dl.cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, *y)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("缺少文本：{label}"))
}

fn find_text_opt(dl: &DrawList, label: &str) -> Option<(f32, f32)> {
    dl.cmds.iter().find_map(|c| match c {
        DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, *y)),
        _ => None,
    })
}

fn click(ui: &mut Ui, data: &Data, p: &mut PlayerInv, x: f32, y: f32) -> Vec<UiAction> {
    ui.event(&UiEvent::Move { x, y }, data, p, None);
    let actions = ui.event(
        &UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        data,
        p,
        None,
    );
    ui.event(
        &UiEvent::Release {
            button: Button::Left,
        },
        data,
        p,
        None,
    );
    actions
}

fn open_audio_tab(ui: &mut Ui, data: &Data, p: &mut PlayerInv) -> DrawList {
    ui.event(&UiEvent::Key(Key::Escape), data, p, None);
    let mut list = DrawList::default();
    ui.draw(data, p, None, &mut list);
    let (sx, sy) = find_text(&list, "设置");
    click(ui, data, p, sx, sy + 8.0);
    let mut list = DrawList::default();
    ui.draw(data, p, None, &mut list);
    let (tx, ty) = find_text(&list, "声音");
    click(ui, data, p, tx, ty + 8.0);
    let mut list = DrawList::default();
    ui.draw(data, p, None, &mut list);
    list
}

#[test]
fn output_device_round_trips_and_blank_normalizes_to_none() {
    let legacy = Settings::from_json("{}").expect("旧设置应可读取");
    assert_eq!(legacy.output_device, None);

    let trimmed = Settings::from_json(r#"{"output_device": "  Headphones  "}"#).unwrap();
    assert_eq!(trimmed.output_device.as_deref(), Some("Headphones"));
    let round_trip = Settings::from_json(&trimmed.to_json()).unwrap();
    assert_eq!(round_trip.output_device.as_deref(), Some("Headphones"));

    let blank = Settings::from_json(r#"{"output_device": "   "}"#).unwrap();
    assert_eq!(blank.output_device, None);
}

#[test]
fn audio_tab_lists_devices_switches_and_displays_failure_notice() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let mut player = PlayerInv::new();
    let mut ui = Ui::new((900.0, 700.0), Settings::default());
    ui.set_audio_devices(vec!["Speakers".to_owned(), "Headphones".to_owned()]);

    let list = open_audio_tab(&mut ui, &data, &mut player);
    for expected in [
        "输出设备: 默认输出设备",
        "输出设备: Speakers",
        "输出设备: Headphones",
    ] {
        find_text(&list, expected);
    }
    find_text(&list, "当前");

    // 切换到 Headphones。
    let (hx, hy) = find_text(&list, "输出设备: Headphones");
    let actions = click(&mut ui, &data, &mut player, hx + 8.0, hy + 8.0);
    assert!(matches!(
        actions.as_slice(),
        [UiAction::SettingsChanged(s)] if s.output_device.as_deref() == Some("Headphones")
    ));
    assert_eq!(ui.settings.output_device.as_deref(), Some("Headphones"));

    // 模拟切换失败提示：应在声音页以警示色可见渲染。
    let err = "切换输出设备失败：找不到输出设备".to_owned();
    ui.set_audio_notice(Some(err.clone()));
    let mut list = DrawList::default();
    ui.draw(&data, &player, None, &mut list);
    // 菜单有自己的外观，警示色随外观换。
    let warn = ui.settings.look().palette().map_or(WARN, |p| p.warn);
    let has_warn_notice = list
        .cmds
        .iter()
        .any(|c| matches!(c, DrawCmd::Text { text, color, .. } if text == &err && *color == warn));
    assert!(has_warn_notice, "应以警示色渲染切换失败提示");

    // 切回默认输出设备后应清除旧提示并产出 SettingsChanged。
    let (dx, dy) = find_text(&list, "输出设备: 默认输出设备");
    let actions = click(&mut ui, &data, &mut player, dx + 8.0, dy + 8.0);
    assert!(matches!(
        actions.as_slice(),
        [UiAction::SettingsChanged(s)] if s.output_device.is_none()
    ));
    assert_eq!(ui.settings.output_device, None);
    let mut list = DrawList::default();
    ui.draw(&data, &player, None, &mut list);
    assert!(
        find_text_opt(&list, &err).is_none(),
        "切换后应清除旧失败提示"
    );
}

#[test]
fn offline_saved_device_stays_visible_in_audio_tab() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let mut player = PlayerInv::new();
    let settings = Settings {
        output_device: Some("USB DAC".to_owned()),
        ..Settings::default()
    };
    let mut ui = Ui::new((900.0, 700.0), settings);
    ui.set_audio_devices(vec!["Speakers".to_owned()]);

    let list = open_audio_tab(&mut ui, &data, &mut player);
    find_text(&list, "输出设备: 默认输出设备");
    find_text(&list, "输出设备: Speakers");
    let (_, uy) = find_text(&list, "输出设备: USB DAC");
    let (_, cy) = find_text(&list, "当前");
    assert!((uy - cy).abs() < 1.0, "离线但已选中的设备应保留选中标记");
}

#[test]
fn keyboard_navigation_selects_output_device() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let mut player = PlayerInv::new();
    let mut ui = Ui::new((900.0, 700.0), Settings::default());
    ui.set_audio_devices(vec!["Speakers".to_owned(), "Headphones".to_owned()]);
    open_audio_tab(&mut ui, &data, &mut player);

    // 声音页共 8 个静态控件 + 默认设备(idx 8) + Speakers(idx 9) + Headphones(idx 10)，双列下 4 次 Down + 1 次 Right 到 Speakers。
    for _ in 0..4 {
        ui.event(&UiEvent::Key(Key::Down), &data, &mut player, None);
    }
    ui.event(&UiEvent::Key(Key::Right), &data, &mut player, None);
    let actions = ui.event(&UiEvent::Key(Key::Enter), &data, &mut player, None);
    assert!(matches!(
        actions.as_slice(),
        [UiAction::SettingsChanged(s)] if s.output_device.as_deref() == Some("Speakers")
    ));
}
