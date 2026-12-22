use mw_ui::{
    Button, DrawCmd, DrawList, Key, PackSelection, Settings, Title, TitleAction, UiEvent,
    WorldProfileKind,
};

const SIZE: (f32, f32) = (640.0, 400.0);

fn at(list: &DrawList, label: &str) -> (f32, f32) {
    list.cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, *y + 6.0)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("缺少 {label}"))
}

fn click(t: &mut Title, label: &str) -> Vec<TitleAction> {
    let mut list = DrawList::default();
    t.draw(&mut list);
    let (x, y) = at(&list, label);
    t.event(&UiEvent::Move { x, y });
    t.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    })
}

#[test]
fn the_title_offers_every_entry_and_reports_choices() {
    let mut t = Title::new(SIZE, Settings::default(), true);
    let mut list = DrawList::default();
    t.draw(&mut list);
    let texts: Vec<_> = list.texts().map(str::to_owned).collect();
    for want in ["mw-game", "新建世界", "继续游戏", "设置", "退出游戏"] {
        assert!(texts.iter().any(|x| x == want), "缺少 {want}");
    }
    assert_eq!(click(&mut t, "继续游戏"), vec![TitleAction::Continue]);
    assert_eq!(click(&mut t, "退出游戏"), vec![TitleAction::Exit]);
    // 点“新建世界”先进新建页，页里点“创建世界”才产出动作。
    assert!(click(&mut t, "新建世界").is_empty());
    assert_eq!(
        click(&mut t, "创建世界"),
        vec![TitleAction::CreateWorld {
            seed_text: String::new(),
            profile: WorldProfileKind::Stable,
            flat: false,
            packs: PackSelection::default(),
        }]
    );
}

#[test]
fn continue_is_disabled_without_a_save() {
    let mut t = Title::new(SIZE, Settings::default(), false);
    assert!(click(&mut t, "继续游戏").is_empty());
}

#[test]
fn settings_open_in_place_and_return_to_the_title() {
    let mut t = Title::new(SIZE, Settings::default(), true);
    assert!(click(&mut t, "设置").is_empty());
    let mut list = DrawList::default();
    t.draw(&mut list);
    assert!(list.texts().any(|x| x == "视距"));
    let done = click(&mut t, "完成");
    assert!(matches!(done[..], [TitleAction::SettingsDone(_)]));
    let mut list = DrawList::default();
    t.draw(&mut list);
    assert!(list.texts().any(|x| x == "新建世界"));
}

fn type_text(t: &mut Title, text: &str) {
    for c in text.chars() {
        t.event(&UiEvent::Char(c));
    }
}

#[test]
fn the_create_page_hands_over_the_typed_seed() {
    let mut t = Title::new(SIZE, Settings::default(), false);
    assert!(t.event(&UiEvent::Key(Key::Enter)).is_empty());
    assert!(t.is_text_editing());
    type_text(&mut t, "  春分 42 ");
    t.event(&UiEvent::Key(Key::Backspace));
    assert_eq!(
        t.event(&UiEvent::Key(Key::Enter)),
        vec![TitleAction::CreateWorld {
            seed_text: "春分 42".into(),
            profile: WorldProfileKind::Stable,
            flat: false,
            packs: PackSelection::default(),
        }]
    );
}

#[test]
fn escape_leaves_the_create_page_and_clears_the_input() {
    let mut t = Title::new(SIZE, Settings::default(), false);
    t.event(&UiEvent::Key(Key::Enter));
    type_text(&mut t, "old");
    t.event(&UiEvent::Key(Key::Escape));
    assert!(!t.is_text_editing());
    t.event(&UiEvent::Key(Key::Enter));
    assert_eq!(
        t.event(&UiEvent::Key(Key::Enter)),
        vec![TitleAction::CreateWorld {
            seed_text: String::new(),
            profile: WorldProfileKind::Stable,
            flat: false,
            packs: PackSelection::default(),
        }],
        "再次打开时上次输入已清空"
    );
}

#[test]
fn the_seed_field_is_capped_and_ignores_control_characters() {
    let mut t = Title::new(SIZE, Settings::default(), false);
    t.event(&UiEvent::Key(Key::Enter));
    type_text(&mut t, &"9".repeat(200));
    t.event(&UiEvent::Char('\n'));
    let TitleAction::CreateWorld { seed_text, .. } = t.event(&UiEvent::Key(Key::Enter)).remove(0)
    else {
        panic!("expected CreateWorld");
    };
    assert_eq!(seed_text.chars().count(), 64);
}

#[test]
fn create_page_toggles_world_profile_and_resets_to_stable() {
    let mut t = Title::new(SIZE, Settings::default(), false);
    t.event(&UiEvent::Key(Key::Enter));
    assert!(click(&mut t, "稳定（单线程）").is_empty());
    let mut list = DrawList::default();
    t.draw(&mut list);
    assert!(list.texts().any(|x| x == "测试（区域并行）"));
    assert!(list.texts().any(|x| x.contains("不兼容稳定世界")));
    assert_eq!(
        click(&mut t, "创建世界"),
        vec![TitleAction::CreateWorld {
            seed_text: String::new(),
            profile: WorldProfileKind::Test,
            flat: false,
            packs: PackSelection::default(),
        }]
    );
    t.event(&UiEvent::Key(Key::Escape));
    t.event(&UiEvent::Key(Key::Enter));
    assert_eq!(
        click(&mut t, "创建世界"),
        vec![TitleAction::CreateWorld {
            seed_text: String::new(),
            profile: WorldProfileKind::Stable,
            flat: false,
            packs: PackSelection::default(),
        }]
    );
}

#[test]
fn create_page_toggles_packs_supports_empty_and_couples_vault_factory() {
    let mut t = Title::new(SIZE, Settings::default(), false);
    t.event(&UiEvent::Key(Key::Enter));
    assert!(click(&mut t, "工厂: 启用").is_empty());
    let mut list = DrawList::default();
    t.draw(&mut list);
    assert!(list.texts().any(|x| x == "工厂: 关闭"));
    assert!(list.texts().any(|x| x == "库网: 关闭"));

    assert!(click(&mut t, "库网: 关闭").is_empty());
    let mut list = DrawList::default();
    t.draw(&mut list);
    assert!(list.texts().any(|x| x == "工厂: 启用"));
    assert!(list.texts().any(|x| x == "库网: 启用"));

    for label in ["工厂: 启用", "农耕: 启用", "畜牧: 启用", "战斗: 启用"] {
        assert!(click(&mut t, label).is_empty());
    }
    assert_eq!(
        click(&mut t, "创建世界"),
        vec![TitleAction::CreateWorld {
            seed_text: String::new(),
            profile: WorldProfileKind::Stable,
            flat: false,
            packs: PackSelection::sandbox_only(),
        }]
    );

    t.event(&UiEvent::Key(Key::Escape));
    t.event(&UiEvent::Key(Key::Enter));
    assert_eq!(
        click(&mut t, "创建世界"),
        vec![TitleAction::CreateWorld {
            seed_text: String::new(),
            profile: WorldProfileKind::Stable,
            flat: false,
            packs: PackSelection::default(),
        }]
    );
}

#[test]
fn sandbox_host_has_no_pack_controls_or_hidden_focus_stops() {
    let mut t = Title::new((520., 340.), Settings::default(), false)
        .with_available_packs(PackSelection::sandbox_only());
    t.event(&UiEvent::Key(Key::Enter));
    let mut list = DrawList::default();
    t.draw(&mut list);
    assert!(!list
        .texts()
        .any(|x| x == "可选玩法包" || x.contains(": 启用")));
    for key in [Key::Up, Key::Up, Key::Up, Key::Enter, Key::Down, Key::Down] {
        assert!(t.event(&UiEvent::Key(key)).is_empty());
    }
    assert_eq!(
        t.event(&UiEvent::Key(Key::Enter)),
        vec![TitleAction::CreateWorld {
            seed_text: String::new(),
            profile: WorldProfileKind::Test,
            flat: false,
            packs: PackSelection::sandbox_only(),
        }]
    );
}

#[test]
fn available_pack_buttons_keep_their_identity_after_filtering_and_reset() {
    let mut t = Title::new(SIZE, Settings::default(), false).with_available_packs(PackSelection {
        vault: true, // 宿主缺少工厂时不允许库网反向打开工厂。
        farm: true,
        combat: true,
        ..PackSelection::sandbox_only()
    });
    t.event(&UiEvent::Key(Key::Enter));
    let mut list = DrawList::default();
    t.draw(&mut list);
    assert!(!list
        .texts()
        .any(|x| matches!(x, "工厂: 启用" | "库网: 启用" | "畜牧: 启用")));
    click(&mut t, "农耕: 启用");
    let actions = click(&mut t, "创建世界");
    let [TitleAction::CreateWorld { packs, .. }] = &actions[..] else {
        panic!("expected CreateWorld");
    };
    assert_eq!(
        *packs,
        PackSelection {
            combat: true,
            ..PackSelection::sandbox_only()
        }
    );
    t.event(&UiEvent::Key(Key::Escape));
    t.event(&UiEvent::Key(Key::Enter));
    let mut list = DrawList::default();
    t.draw(&mut list);
    assert!(list.texts().any(|x| x == "农耕: 启用"));
    assert!(list.texts().any(|x| x == "战斗: 启用"));
}

#[test]
fn trials_appear_only_when_the_host_offers_them() {
    let mut list = DrawList::default();
    Title::new(SIZE, Settings::default(), false).draw(&mut list);
    assert!(!list.texts().any(|x| x == "功能试玩"));

    let mut t = Title::new(SIZE, Settings::default(), false).with_trials(vec!["vehicles", "blast"]);
    assert!(click(&mut t, "功能试玩").is_empty());
    assert_eq!(
        click(&mut t, "炸药"),
        vec![TitleAction::OpenTrial { id: "blast" }]
    );
    assert_eq!(
        t.event(&UiEvent::Key(Key::Enter)),
        vec![TitleAction::OpenTrial { id: "blast" }]
    );
    t.event(&UiEvent::Key(Key::Escape));
    let mut list = DrawList::default();
    t.draw(&mut list);
    assert!(list.texts().any(|x| x == "新建世界"));
}
