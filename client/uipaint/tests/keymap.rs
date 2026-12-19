//! 验证物理键名到 egui 按键的映射覆盖常见符号键，且无法映射的绑定不会回退触发默认键。

use egui::{Event, Key, Modifiers};
use mw_uipaint::{KeyMap, Translator};

fn key_event(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn defaults_match_standard_inventory_recipe_and_swap_keys() {
    let km = KeyMap::default();
    assert_eq!(km.inventory, Some(Key::E));
    assert_eq!(km.recipes, Some(Key::U));
    assert_eq!(km.swap_hands, Some(Key::F));

    let mut t = Translator::new(1.0);
    assert_eq!(
        t.translate(
            &[key_event(Key::E), key_event(Key::U), key_event(Key::F)],
            0.0,
            false
        ),
        vec![
            mw_ui::UiEvent::Key(mw_ui::Key::Inventory),
            mw_ui::UiEvent::Key(mw_ui::Key::Recipes),
            mw_ui::UiEvent::Key(mw_ui::Key::SwapHands),
        ]
    );
}

#[test]
fn symbol_navigation_numpad_letter_digit_and_function_keys_map_properly() {
    let symbols = [
        ("BracketLeft", Key::OpenBracket),
        ("BracketRight", Key::CloseBracket),
        ("Backslash", Key::Backslash),
        ("Semicolon", Key::Semicolon),
        ("Quote", Key::Quote),
        ("Backquote", Key::Backtick),
        ("Comma", Key::Comma),
        ("Period", Key::Period),
        ("Slash", Key::Slash),
        ("Minus", Key::Minus),
        ("Equal", Key::Equals),
        ("Space", Key::Space),
        ("Tab", Key::Tab),
        ("Insert", Key::Insert),
        ("Delete", Key::Delete),
        ("Home", Key::Home),
        ("End", Key::End),
        ("PageUp", Key::PageUp),
        ("PageDown", Key::PageDown),
        ("ArrowUp", Key::ArrowUp),
        ("ArrowDown", Key::ArrowDown),
        ("ArrowLeft", Key::ArrowLeft),
        ("ArrowRight", Key::ArrowRight),
        ("Numpad0", Key::Num0),
        ("Numpad9", Key::Num9),
        ("KeyA", Key::A),
        ("KeyZ", Key::Z),
        ("Digit0", Key::Num0),
        ("Digit9", Key::Num9),
        ("F1", Key::F1),
        ("F35", Key::F35),
    ];
    for (name, expected) in symbols {
        let km = KeyMap::from_names(name, "KeyU", "KeyF");
        assert_eq!(km.inventory, Some(expected), "failed to map {name}");
    }

    let mut t = Translator::new(1.0);
    t.keys = KeyMap::from_names("BracketLeft", "Semicolon", "Backquote");
    assert_eq!(
        t.translate(
            &[
                key_event(Key::OpenBracket),
                key_event(Key::Semicolon),
                key_event(Key::Backtick),
            ],
            0.0,
            false
        ),
        vec![
            mw_ui::UiEvent::Key(mw_ui::Key::Inventory),
            mw_ui::UiEvent::Key(mw_ui::Key::Recipes),
            mw_ui::UiEvent::Key(mw_ui::Key::SwapHands),
        ]
    );
    assert!(
        t.translate(
            &[key_event(Key::E), key_event(Key::U), key_event(Key::F)],
            0.0,
            false
        )
        .is_empty(),
        "改键后原默认 E/U/F 不应再触发动作"
    );
}

#[test]
fn non_keyboard_or_unknown_names_do_not_fall_back_to_defaults() {
    let km = KeyMap::from_names("MouseBack", "ShiftLeft", "ControlLeft");
    assert_eq!(km.inventory, None);
    assert_eq!(km.recipes, None);
    assert_eq!(km.swap_hands, None);

    let mut t = Translator::new(1.0);
    t.keys = km;
    assert!(
        t.translate(
            &[key_event(Key::E), key_event(Key::U), key_event(Key::F)],
            0.0,
            false
        )
        .is_empty(),
        "鼠标键或修饰键绑定不应静默回退到 E/U/F"
    );

    let weird = KeyMap::from_names("KeyLeft", "F99", "");
    assert_eq!(weird.inventory, None);
    assert_eq!(weird.recipes, None);
    assert_eq!(weird.swap_hands, None);
}
