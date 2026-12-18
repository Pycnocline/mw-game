use super::GameUi;
use egui::{Event, Key, Modifiers, RawInput};
use mw_ui::{Settings, UiAction};

fn frame(ui: &mut GameUi, events: Vec<Event>) {
    let input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280., 800.),
        )),
        events,
        ..Default::default()
    };
    let _ = egui::Context::default().run(input, |ctx| ui.run(ctx));
}

fn key(k: Key) -> Event {
    Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn game_ui() -> GameUi {
    GameUi::new(Settings::default()).unwrap()
}

#[test]
fn escape_opens_and_closes_the_pause_menu_and_pauses_the_game() {
    let mut ui = game_ui();
    frame(&mut ui, vec![key(Key::Escape)]);
    assert!(ui.open() && ui.paused());
    assert_eq!(ui.take_actions(), vec![UiAction::Opened]);
    frame(&mut ui, vec![key(Key::Escape)]);
    assert!(!ui.open() && !ui.paused());
    assert_eq!(ui.take_actions(), vec![UiAction::Closed]);
}

#[test]
fn e_and_u_open_inventory_and_recipes_without_pausing() {
    let mut ui = game_ui();
    frame(&mut ui, vec![key(Key::E)]);
    assert!(ui.open() && !ui.paused());
    frame(&mut ui, vec![key(Key::E)]);
    assert!(!ui.open());
    frame(&mut ui, vec![key(Key::U)]);
    assert!(ui.open(), "配方查询打开");
    let actions = ui.take_actions();
    assert_eq!(
        actions.iter().filter(|a| **a == UiAction::Opened).count(),
        2
    );
}

#[test]
fn without_an_open_screen_game_keys_are_left_to_the_game() {
    let mut ui = game_ui();
    frame(&mut ui, vec![key(Key::Num3), Event::Text("x".into())]);
    let wheel = Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0., -1.),
        modifiers: Modifiers::NONE,
    };
    frame(&mut ui, vec![wheel]);
    assert_eq!(ui.player.selected, 0);
    assert!(ui.take_actions().is_empty() && !ui.open());
}

#[test]
fn other_panels_take_over_and_close_any_open_screen() {
    let mut ui = game_ui();
    frame(&mut ui, vec![key(Key::E)]);
    assert!(ui.open());
    ui.active = false;
    frame(&mut ui, vec![key(Key::Escape)]);
    assert!(!ui.open() && !ui.ui.wants_pointer());
    assert!(
        ui.take_actions().len() == 1,
        "只有打开那一次，不响应别的面板里的按键"
    );
}

#[test]
fn settings_round_trip_and_broken_file_falls_back_with_a_message() {
    let dir = std::env::temp_dir().join(format!("mw-settings-test-{}", std::process::id()));
    std::env::set_var("MW_SAVE_DIR", &dir);
    let (fresh, problem) = crate::storage::load_settings();
    assert_eq!((fresh, problem), (Settings::default(), None));
    let custom = Settings {
        sensitivity: 1.5,
        gui_scale: 3.0,
        ..Settings::default()
    };
    crate::storage::save_settings(&custom).unwrap();
    assert_eq!(crate::storage::load_settings(), (custom, None));
    std::fs::write(dir.join("settings.json"), "{").unwrap();
    let (fallback, problem) = crate::storage::load_settings();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(fallback, Settings::default());
    assert!(problem.is_some());
}
