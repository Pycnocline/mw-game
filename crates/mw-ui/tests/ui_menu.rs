use mw_items::PlayerInv;
use mw_ui::{Button, Data, DrawCmd, DrawList, Key, Rect, Screen, Settings, Ui, UiAction, UiEvent};
mod common;
use common::*;

#[test]
fn menu_flow_and_settings_sliders() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    assert_eq!(
        ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None),
        vec![UiAction::Opened]
    );
    assert!(ui.pauses_game());
    let mut list = DrawList::default();
    ui.draw(&d, &p, None, &mut list);
    let texts: Vec<_> = list.texts().map(str::to_owned).collect();
    for t in ["继续游戏", "设置", "保存游戏", "退出游戏"] {
        assert!(texts.iter().any(|x| x == t), "缺少 {t}");
    }
    let find = |list: &DrawList, label: &str| -> Rect {
        // 按钮文字锚点在按钮水平中心，行高 30。
        list.cmds
            .iter()
            .find_map(|c| match c {
                DrawCmd::Text { x, y, text, .. } if text == label => {
                    Some(Rect::new(x - 10.0, y - 8.0, 20.0, 16.0))
                }
                _ => None,
            })
            .unwrap()
    };
    let target = find(&list, "设置");
    ui.event(
        &UiEvent::Move {
            x: target.x + 10.0,
            y: target.y + 8.0,
        },
        &d,
        &mut p,
        None,
    );
    press(&mut ui, &d, &mut p, Button::Left, false);
    release(&mut ui, &d, &mut p, Button::Left);
    let mut list = DrawList::default();
    ui.draw(&d, &p, None, &mut list);
    let t = find(&list, "视距");
    // 滑块在同一行右侧：整行可点，拖到最右端应为最大视距。
    // 视距在第一列，格宽 (520 - 2*PAD - 10 - 12) / 2；点到格子最右端。
    let cell_x = t.x + 10.0 - 4.0;
    ui.event(
        &UiEvent::Move {
            x: cell_x + (520.0 - 2.0 * mw_ui::theme::PAD - 22.0) / 2.0 - 0.5,
            y: t.y + 20.0,
        },
        &d,
        &mut p,
        None,
    );
    let a = press(&mut ui, &d, &mut p, Button::Left, false);
    release(&mut ui, &d, &mut p, Button::Left);
    assert!(matches!(a.as_slice(), [UiAction::SettingsChanged(s)] if s.render_distance == 64));
    assert_eq!(ui.settings.render_distance, 64);
    ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
    assert_eq!(
        ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None),
        vec![UiAction::Closed]
    );
    assert!(!ui.pauses_game());
}

#[test]
fn settings_json_is_forward_compatible_and_clamped() {
    let s = Settings::from_json(r#"{"fov": 500, "render_distance": 1}"#).unwrap();
    assert_eq!((s.fov, s.render_distance, s.vsync), (110.0, 2, true));
    assert_eq!(Settings::from_json(&s.to_json()).unwrap(), s);
    assert!(Settings::from_json("{").is_err());
}

#[test]
fn recipe_screen_search_select_and_show_missing() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    ui.enable_recipes();
    ui.event(&UiEvent::Key(Key::Recipes), &d, &mut p, None);
    for c in "齿轮".chars() {
        ui.event(&UiEvent::Char(c), &d, &mut p, None);
    }
    let Screen::Recipes(s) = &mut ui.screen else {
        panic!("未打开配方查询")
    };
    s.show(
        w.items.id("gear").unwrap(),
        mw_ui::recipe_view::Mode::HowToMake,
    );
    let mut list = DrawList::default();
    ui.draw(&d, &p, None, &mut list);
    let texts: Vec<&str> = list.texts().collect();
    assert!(
        texts.contains(&"齿轮") && texts.contains(&"缺少材料"),
        "{texts:?}"
    );
    // 基础工作台配方用四枚铁锭。
    p.inv.set(0, Some(stack(&w, "iron_ingot", 4)));
    let mut list = DrawList::default();
    ui.draw(&d, &p, None, &mut list);
    assert!(list.texts().any(|t| t == "材料齐全"));
    ui.event(&UiEvent::Key(Key::Tab), &d, &mut p, None);
    ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
    assert!(!ui.wants_pointer());
}

#[test]
fn leaving_actions_close_the_menu() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
    let mut list = DrawList::default();
    ui.draw(&d, &p, None, &mut list);
    let at = list
        .cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text { x, y, text, .. } if text == "返回标题" => Some((*x, *y + 8.0)),
            _ => None,
        })
        .unwrap();
    ui.event(&UiEvent::Move { x: at.0, y: at.1 }, &d, &mut p, None);
    let a = ui.event(
        &UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        &d,
        &mut p,
        None,
    );
    assert_eq!(a, vec![UiAction::QuitToTitle]);
    assert!(!ui.wants_pointer(), "返回标题后界面应已关闭");
}

#[test]
fn resizing_keeps_the_menu_but_closes_other_screens() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
    ui.resize((800.0, 450.0));
    assert!(ui.pauses_game());
    ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
    ui.open_inventory(false);
    ui.resize((800.0, 450.0));
    assert!(!ui.wants_pointer());
}

#[test]
fn dev_probe_toggle_persists() {
    use mw_ui::settings::{Field, Settings};
    let mut s = Settings::default();
    assert!(!s.dev_probe && Settings::is_toggle(Field::DevProbe));
    s.toggle(Field::DevProbe);
    let back = Settings::from_json(&s.to_json()).unwrap();
    assert!(back.dev_probe);
    assert!(!Settings::from_json("{}").unwrap().dev_probe);
}

#[test]
fn thread_budget_settings_default_clamp_and_round_trip() {
    use mw_ui::settings::{Field, Settings};
    let legacy = Settings::from_json("{}").unwrap();
    assert!(legacy.thread_auto);
    assert_eq!((legacy.sim_threads, legacy.chunk_threads), (1, 1));
    let mut s = legacy;
    assert!(Settings::is_toggle(Field::ThreadAuto));
    assert_eq!(s.value_text(Field::ThreadAuto), "自动");
    s.toggle(Field::ThreadAuto);
    assert_eq!(s.value_text(Field::ThreadAuto), "手动");
    s.set_fraction(Field::SimThreads, 0.5);
    s.set_fraction(Field::ChunkThreads, 1.0);
    let back = Settings::from_json(&s.to_json()).unwrap();
    assert!(!back.thread_auto);
    assert_eq!(back.sim_threads, 33);
    assert_eq!(back.chunk_threads, 64);
    let clamped = Settings::from_json(r#"{"sim_threads": 0, "chunk_threads": 9999}"#).unwrap();
    assert_eq!((clamped.sim_threads, clamped.chunk_threads), (1, 1024));
}

#[test]
fn recipe_tree_tab_opens_the_flow_chart() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    ui.enable_recipes();
    ui.allow_all_stations();
    ui.open_flow(&d, &mw_items::flow::Res::Item(w.items.id("chest").unwrap()));
    let draw = |ui: &Ui, p: &PlayerInv| {
        let mut list = DrawList::default();
        ui.draw(&d, p, None, &mut list);
        list.texts().map(str::to_owned).collect::<Vec<_>>()
    };
    let texts = draw(&ui, &p);
    assert!(texts.iter().any(|t| t == "还缺 ×2"), "{texts:?}");
    p.inv.set(0, Some(stack(&w, "log", 2)));
    assert!(draw(&ui, &p).iter().any(|t| t == "手里够了"));
    ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
    assert!(!ui.flow_open());
    // 背包旁的配方窗口里按 Tab 也能打开。
    ui.open_inventory(false);
    let chest = w.items.id("chest").unwrap();
    ui.dock_mut()
        .window
        .open(mw_ui::recipe_window::Target::Item {
            item: chest,
            uses: false,
        });
    ui.event(&UiEvent::Key(Key::Tab), &d, &mut p, None);
    assert!(ui.flow_open());
}

#[test]
fn base_ui_hides_recipe_panel_and_scopes_stations() {
    use mw_items::{Kind, Recipe};
    let mut w = world();
    let gear = w.items.id("gear").unwrap();
    let iron = w.items.id("iron_ingot").unwrap();
    w.recipes
        .add(Recipe {
            id: "press_only_test".into(),
            station: "press".into(),
            output: mw_items::ItemStack::new(gear, 1),
            kind: Kind::Process {
                inputs: vec![mw_items::ItemStack::new(iron, 1)],
                time_ms: 1000,
                energy: 10,
            },
        })
        .unwrap();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(SIZE, Settings::default()), PlayerInv::new());
    assert!(ui
        .event(&UiEvent::Key(Key::Recipes), &d, &mut p, None)
        .is_empty());
    assert!(
        matches!(ui.screen, Screen::Hud),
        "未启用配方查询时忽略 U 键"
    );

    ui.enable_recipes();
    ui.event(&UiEvent::Key(Key::Recipes), &d, &mut p, None);
    let Screen::Recipes(s) = &mut ui.screen else {
        panic!("启用后应打开配方查询")
    };
    s.show(gear, mw_ui::recipe_view::Mode::HowToMake);
    let mut list = DrawList::default();
    ui.draw(&d, &p, None, &mut list);
    assert!(
        !list.texts().any(|t| t.contains("1/2")),
        "未登记 press 配方站时应过滤掉机器配方"
    );

    ui.register_stations(["press"]);
    let mut list = DrawList::default();
    ui.draw(&d, &p, None, &mut list);
    assert!(
        list.texts().any(|t| t.contains("1/2")),
        "登记 press 后应展示该配方站"
    );
}
