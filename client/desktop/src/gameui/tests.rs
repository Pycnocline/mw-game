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
    let _ = egui::Context::default().run_ui(input, |root| ui.run(root.ctx()));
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
    assert!(ui.open() && !ui.paused(), "配方查询打开");
    let actions = ui.take_actions();
    assert_eq!(
        actions.iter().filter(|a| **a == UiAction::Opened).count(),
        2
    );
}

#[test]
fn base_recipe_book_and_device_tab_are_enabled_without_factory() {
    let mut ui = game_ui();
    assert!(ui.ui.recipes_enabled());
    ui.toggle_mode().unwrap();
    frame(&mut ui, vec![key(Key::E)]);
    let mw_ui::Screen::Creative(creative) = &ui.ui.screen else {
        panic!("创造模式按 E 应打开创造物品栏");
    };
    assert!(
        creative.tab_names().contains(&"ui.creative.tab.device"),
        "tabs: {:?}",
        creative.tab_names()
    );
    assert!(ui.recipes.all().iter().any(|r| r.station == "hand"));
    assert!(ui.recipes.all().iter().any(|r| r.station == "workbench"));
    assert!(ui.recipes.all().iter().any(|r| r.station == "furnace"));
    #[cfg(not(feature = "factory"))]
    assert!(
        ui.recipes
            .all()
            .iter()
            .all(|r| matches!(r.station.as_str(), "hand" | "workbench" | "furnace")),
        "纯底座不含工厂专属配方站"
    );
}

#[test]
fn without_an_open_screen_game_keys_are_left_to_the_game() {
    let mut ui = game_ui();
    frame(&mut ui, vec![key(Key::Num3), Event::Text("x".into())]);
    let wheel = Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        phase: egui::TouchPhase::Move,
        delta: egui::vec2(0., -1.),
        modifiers: Modifiers::NONE,
    };
    frame(&mut ui, vec![wheel]);
    assert_eq!(ui.player_mut().selected, 0);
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
    // 实验版的设置放在子目录里，按实际存档目录写坏文件。
    let broken = crate::storage::directory().unwrap().join("settings.json");
    std::fs::write(broken, "{").unwrap();
    let (fallback, problem) = crate::storage::load_settings();
    assert_eq!(fallback, Settings::default());
    assert!(problem.is_some());
    // 写不进去（目标名上是个非空目录）时，这次运行里读到的仍是刚改的那份。
    let path = crate::storage::directory().unwrap().join("settings.json");
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir_all(path.join("x")).unwrap();
    let changed = Settings {
        sensitivity: 2.0,
        ..Settings::default()
    };
    assert!(crate::storage::save_settings(&changed).is_err());
    assert_eq!(crate::storage::load_settings(), (changed, None));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn modes_keep_separate_inventories_and_round_trip_through_the_save() {
    use crate::survival::Mode;
    use mw_items::ItemStack;
    let mut ui = game_ui();
    let coal = ui.items.id("coal").unwrap();
    let items = ui.items.clone();
    ui.player_mut().give(&items, ItemStack::new(coal, 5));
    assert_eq!(ui.toggle_mode(), Ok(Mode::Creative));
    assert_eq!(ui.player_mut().inv.count(coal), 0, "创造背包里没有生存的煤");
    assert!(
        ui.player_mut().held().is_none(),
        "切换模式不往创造背包里塞东西"
    );
    let text = ui.snapshot();
    assert_eq!(ui.toggle_mode(), Ok(Mode::Survival));
    assert_eq!(ui.player_mut().inv.count(coal), 5);
    let mut other = game_ui();
    other.restore(&text).unwrap();
    assert_eq!(other.mode(), Mode::Creative);
    other.toggle_mode().unwrap();
    assert_eq!(other.player().inv.count(coal), 5);
    assert!(other.restore("{\"mode\":\"x\"}").is_err());
    other.reset();
    assert_eq!(other.mode(), Mode::Survival);
    assert_eq!(other.player().inv.count(coal), 0);
}

#[test]
fn cannot_switch_modes_while_a_screen_is_open() {
    let mut ui = game_ui();
    frame(&mut ui, vec![key(Key::E)]);
    assert!(ui.toggle_mode().is_err());
}

/// 窗口循环走的是 `GameUi::run`（只画打开的界面，快捷栏另画），准星信息卡必须在这条路上出现。
#[test]
fn the_look_card_is_painted_by_the_window_path() {
    let mut ui = game_ui();
    let card = mw_ui::LookCard {
        icon: None,
        lines: vec!["压印机".into(), "base:press · 来源 base".into()],
    };
    ui.ui.set_look(Some(card));
    let input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280., 800.),
        )),
        ..Default::default()
    };
    let out = egui::Context::default().run_ui(input, |root| ui.run(root.ctx()));
    let texts: Vec<String> = out
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect();
    assert!(texts.iter().any(|t| t == "压印机"), "面板标题：{texts:?}");
    assert!(
        texts.iter().any(|t| t.contains("base:press")),
        "id 行：{texts:?}"
    );
    // 打开界面时不画。
    ui.ui.set_look(None);
}

#[test]
fn death_closes_the_open_window_but_leaves_the_pause_menu() {
    let mut ui = GameUi::new(mw_ui::Settings::default()).unwrap();
    ui.ui.resize((960., 540.));
    ui.ui.open_inventory(false);
    ui.close_for_death();
    assert!(matches!(ui.ui.screen, mw_ui::Screen::Hud));
    assert!(ui.take_actions().contains(&mw_ui::UiAction::Closed));
    // Esc 在游戏里开的是暂停菜单，死亡不收它。
    frame(&mut ui, vec![key(Key::Escape)]);
    assert!(matches!(ui.ui.screen, mw_ui::Screen::Menu(_)));
    ui.close_for_death();
    assert!(matches!(ui.ui.screen, mw_ui::Screen::Menu(_)));
}
