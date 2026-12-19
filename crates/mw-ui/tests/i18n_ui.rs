//! Integration tests for `mw-ui` localization: zh_cn/en_us rendering,
//! key parity, overlay overrides, and settings language toggle.

use mw_items::PlayerInv;
use mw_ui::i18n::{
    default_localizer, with_override, LangTable, Locale, BUILTIN_EN_US, BUILTIN_ZH_CN,
};
use mw_ui::keybinds::{function_hint, key_label, KeyBinds};
use mw_ui::settings::{Field, Settings};
use mw_ui::{Button, Data, DrawCmd, DrawList, Key, Title, Ui, UiEvent};

mod common;
use common::*;

fn localizer_for(name: &str) -> mw_ui::i18n::Localizer {
    let mut loc = default_localizer();
    loc.set_locale(Locale::parse(name).unwrap());
    loc
}

fn parse_keys(text: &str) -> Vec<String> {
    let mut keys: Vec<String> = text
        .lines()
        .map(str::trim_start)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.split_once('=').unwrap().0.trim().to_owned())
        .collect();
    keys.sort();
    keys
}

#[test]
fn builtin_zh_cn_and_en_us_packs_have_matching_key_sets() {
    let zh = parse_keys(BUILTIN_ZH_CN);
    let en = parse_keys(BUILTIN_EN_US);
    assert_eq!(zh, en);
    assert!(LangTable::from_text(BUILTIN_ZH_CN).is_ok());
    assert!(LangTable::from_text(BUILTIN_EN_US).is_ok());
}

#[test]
fn title_menu_and_hints_render_in_zh_cn_and_en_us() {
    let title = Title::new(SIZE, Settings::default(), true);
    let keys = KeyBinds::default();

    with_override(localizer_for("zh_cn"), || {
        let mut list = DrawList::default();
        title.draw(&mut list);
        let texts: Vec<_> = list.texts().collect();
        assert!(texts.contains(&"新建世界"));
        assert!(texts.contains(&"继续游戏"));
        assert_eq!(key_label("MouseMiddle"), "鼠标中键");
        assert_eq!(function_hint(&keys), "F1 HUD · F3 调试 · F6 探针 · F7 信息");
    });

    with_override(localizer_for("en_us"), || {
        let mut list = DrawList::default();
        title.draw(&mut list);
        let texts: Vec<_> = list.texts().collect();
        assert!(texts.contains(&"New World"));
        assert!(texts.contains(&"Continue"));
        assert_eq!(key_label("MouseMiddle"), "Mouse Middle");
        assert_eq!(
            function_hint(&keys),
            "F1 HUD · F3 Debug · F6 Probe · F7 Info"
        );
    });
}

#[test]
fn pack_overlay_overrides_builtin_entry() {
    let mut loc = localizer_for("en_us");
    let en = Locale::parse("en_us").unwrap();
    let overlay = LangTable::from_text("ui.title.new_world = Start Journey\n").unwrap();
    loc.load_layer(&en, &overlay);

    with_override(loc, || {
        let title = Title::new(SIZE, Settings::default(), false);
        let mut list = DrawList::default();
        title.draw(&mut list);
        assert!(list.texts().any(|t| t == "Start Journey"));
        assert!(list.texts().any(|t| t == "Settings"));
    });
}

#[test]
fn settings_locale_defaults_round_trips_and_toggles_in_ui_tab() {
    let old = Settings::from_json(r#"{"fov": 80.0}"#).unwrap();
    assert_eq!(old.locale, "zh_cn");

    let mut bad = Settings::from_json(r#"{"locale": "bad-locale!"}"#).unwrap();
    assert_eq!(bad.locale, "zh_cn");
    assert!(Settings::is_toggle(Field::Language));
    bad.toggle(Field::Language);
    assert_eq!(bad.locale, "en_us");
    assert_eq!(Settings::from_json(&bad.to_json()).unwrap().locale, "en_us");

    // Clicking the Language toggle on the Interface tab flips locale and updates rendered text.
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    with_override(localizer_for("zh_cn"), || {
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
        let find_center = |list: &DrawList, label: &str| {
            list.cmds
                .iter()
                .find_map(|c| match c {
                    DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, *y + 6.0)),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing text '{label}'"))
        };
        ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
        let mut list = DrawList::default();
        ui.draw(&d, &p, None, &mut list);
        let settings_btn = find_center(&list, "设置");
        click(&mut ui, &mut p, settings_btn);
        list = DrawList::default();
        ui.draw(&d, &p, None, &mut list);
        let ui_tab_btn = find_center(&list, "界面");
        click(&mut ui, &mut p, ui_tab_btn);
        list = DrawList::default();
        ui.draw(&d, &p, None, &mut list);
        let lang_row = find_center(&list, "语言");
        click(&mut ui, &mut p, (lang_row.0 + 20.0, lang_row.1));
        assert_eq!(ui.settings.locale, "en_us");
        list = DrawList::default();
        ui.draw(&d, &p, None, &mut list);
        assert!(list.texts().any(|t| t == "Done"));
        assert!(list.texts().any(|t| t == "Language"));
        assert!(list.texts().any(|t| t == "English"));
    });
}

#[test]
fn pause_menu_switches_locale_cleanly() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    with_override(localizer_for("en_us"), || {
        let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
        ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
        let mut list = DrawList::default();
        ui.draw(&d, &p, None, &mut list);
        let texts: Vec<_> = list.texts().collect();
        assert!(texts.contains(&"Paused"));
        assert!(texts.contains(&"Resume"));
        assert!(texts.contains(&"Quit"));
    });
}
