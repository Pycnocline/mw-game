//! 集成测试：纯手柄流程（标题新建世界、手柄改键与持久化、标题页键盘改键保存）。

use mw_ui::keybinds::accessibility::Accessibility;
use mw_ui::keybinds::gamepad::PadButton;
use mw_ui::keybinds::pad_adapter::{InputPromptMode, PadAdapter, PadState};
use mw_ui::pad_nav::{route_pad_frame, PadRoute, StickNav};
use mw_ui::{
    Action, DrawCmd, DrawList, Key, PackSelection, Settings, Title, TitleAction, UiEvent,
    WorldProfileKind,
};

mod common;
use common::*;

fn step_pad(
    adapter: &mut PadAdapter,
    stick: &mut StickNav,
    raw: &PadState,
    dt: f32,
    listening_pad: bool,
) -> PadRoute {
    let frame = adapter.update(raw, &Accessibility::default(), dt);
    route_pad_frame(&frame, stick, dt, listening_pad, true)
}

fn find_text(list: &DrawList, label: &str) -> Option<(f32, f32)> {
    list.cmds.iter().find_map(|c| match c {
        DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, *y)),
        _ => None,
    })
}

fn press_btn(
    adapter: &mut PadAdapter,
    stick: &mut StickNav,
    button: PadButton,
    title: &mut Title,
) -> Vec<TitleAction> {
    let mut raw = PadState {
        connected: true,
        ..PadState::default()
    };
    raw.set_button(button, true);
    let mut actions = Vec::new();
    match step_pad(adapter, stick, &raw, 0.016, title.listening_pad()) {
        PadRoute::Bind(b) => actions.extend(title.bind_pad(b)),
        PadRoute::Ui(evs) => {
            for ev in evs {
                actions.extend(title.event(&ev));
            }
        }
        PadRoute::Gameplay => panic!("标题界面打开时不得穿透到游戏"),
    }
    let released = PadState {
        connected: true,
        ..PadState::default()
    };
    let _ = step_pad(adapter, stick, &released, 0.016, title.listening_pad());
    actions
}

#[test]
fn gamepad_only_creates_a_new_world_from_title_even_with_existing_save() {
    let mut adapter = PadAdapter::new();
    let mut stick = StickNav::default();
    let mut title = Title::new(SIZE, Settings::default(), true);

    assert!(press_btn(&mut adapter, &mut stick, PadButton::DpadDown, &mut title).is_empty());
    assert!(press_btn(&mut adapter, &mut stick, PadButton::South, &mut title).is_empty());
    assert!(title.is_text_editing());

    // 焦点顺序：0=世界类型，1=地形，2..=6=玩法包，7=创建，8=返回；首次右方向键落在 7=创建。
    press_btn(&mut adapter, &mut stick, PadButton::DpadRight, &mut title); // None -> 7(创建)
    press_btn(&mut adapter, &mut stick, PadButton::DpadRight, &mut title); // 7 -> 8(返回)
    press_btn(&mut adapter, &mut stick, PadButton::DpadRight, &mut title); // 8 -> 0(模式)
    press_btn(&mut adapter, &mut stick, PadButton::South, &mut title); // 切换为测试模式
    press_btn(&mut adapter, &mut stick, PadButton::DpadRight, &mut title); // 0 -> 1(地形)
    press_btn(&mut adapter, &mut stick, PadButton::DpadRight, &mut title); // 1 -> 2(工厂)
    press_btn(&mut adapter, &mut stick, PadButton::South, &mut title); // 关闭工厂与库网
    press_btn(&mut adapter, &mut stick, PadButton::DpadRight, &mut title); // 2 -> 3(库网)
    press_btn(&mut adapter, &mut stick, PadButton::DpadRight, &mut title); // 3 -> 4(农耕)
    press_btn(&mut adapter, &mut stick, PadButton::DpadRight, &mut title); // 4 -> 5(畜牧)
    press_btn(&mut adapter, &mut stick, PadButton::DpadRight, &mut title); // 5 -> 6(战斗)
    press_btn(&mut adapter, &mut stick, PadButton::DpadRight, &mut title); // 6 -> 7(创建)
    let out = press_btn(&mut adapter, &mut stick, PadButton::South, &mut title);
    assert_eq!(
        out,
        vec![TitleAction::CreateWorld {
            seed_text: String::new(),
            profile: WorldProfileKind::Test,
            flat: false,
            packs: PackSelection {
                factory: false,
                vault: false,
                farm: true,
                husbandry: true,
                combat: true,
            },
        }]
    );
    assert_eq!(adapter.prompt_mode, InputPromptMode::Gamepad);
}

#[test]
fn gamepad_only_rebinds_a_pad_button_from_title_and_persists() {
    let mut adapter = PadAdapter::new();
    let mut stick = StickNav::default();
    let mut title = Title::new(SIZE, Settings::default(), false);

    // 无存档时“继续游戏”禁用，方向键跳过它：0 -> 2 -> 3 -> 4(设置)。
    for _ in 0..4 {
        press_btn(&mut adapter, &mut stick, PadButton::DpadDown, &mut title);
    }
    press_btn(&mut adapter, &mut stick, PadButton::South, &mut title);
    press_btn(&mut adapter, &mut stick, PadButton::RightBumper, &mut title);
    press_btn(&mut adapter, &mut stick, PadButton::DpadRight, &mut title);
    press_btn(&mut adapter, &mut stick, PadButton::DpadDown, &mut title);
    press_btn(&mut adapter, &mut stick, PadButton::South, &mut title);
    assert!(!title.listening_pad());

    let mut list = DrawList::default();
    title.draw(&mut list);
    assert!(find_text(&list, "手柄按键 · 常用").is_some());

    press_btn(&mut adapter, &mut stick, PadButton::DpadDown, &mut title);
    press_btn(&mut adapter, &mut stick, PadButton::South, &mut title);
    assert!(title.listening_pad());

    // 监听期间东面键必须直接绑定（与潜行互换），不得当作取消。
    let actions = press_btn(&mut adapter, &mut stick, PadButton::East, &mut title);
    assert!(!title.listening_pad());
    assert!(actions
        .iter()
        .any(|a| matches!(a, TitleAction::SettingsChanged(_))));
    assert_eq!(
        title.settings().pad_binds.button_of(Action::Jump),
        Some(PadButton::East)
    );
    assert_eq!(
        title.settings().pad_binds.button_of(Action::Sneak),
        Some(PadButton::South)
    );

    let loaded = Settings::from_json(&title.settings().to_json()).unwrap();
    assert_eq!(
        loaded.pad_binds.button_of(Action::Jump),
        Some(PadButton::East)
    );
    assert_eq!(
        loaded.pad_binds.button_of(Action::Sneak),
        Some(PadButton::South)
    );

    press_btn(&mut adapter, &mut stick, PadButton::East, &mut title);
    let done = press_btn(&mut adapter, &mut stick, PadButton::East, &mut title);
    assert!(matches!(done.as_slice(), [TitleAction::SettingsDone(_)]));
}

#[test]
fn title_keyboard_rebind_listens_binds_and_round_trips_json() {
    let mut title = Title::new(SIZE, Settings::default(), false);
    for _ in 0..4 {
        title.event(&UiEvent::Key(Key::Down));
    }
    title.event(&UiEvent::Key(Key::Enter));
    title.event(&UiEvent::Key(Key::NextPage));
    title.event(&UiEvent::Key(Key::Right));
    title.event(&UiEvent::Key(Key::Enter));
    // 按键页按登记顺序列出动作；标题里不列配方查询，探针面板排第 14。
    for _ in 0..14 {
        title.event(&UiEvent::Key(Key::Down));
    }
    title.event(&UiEvent::Key(Key::Enter));
    assert!(title.listening_key());

    let changed = title.bind_key("F9");
    assert!(!title.listening_key());
    assert!(changed
        .iter()
        .any(|a| matches!(a, TitleAction::SettingsChanged(_))));
    assert_eq!(title.settings().keys.key(Action::ProbePanel), "F9");
    assert_eq!(title.settings().keys.action_of("F6"), None);

    let reloaded = Settings::from_json(&title.settings().to_json()).unwrap();
    assert_eq!(reloaded.keys.key(Action::ProbePanel), "F9");
}

#[test]
fn gamepad_reaches_only_the_available_pack_and_can_disable_it() {
    let mut adapter = PadAdapter::new();
    let mut stick = StickNav::default();
    let mut title =
        Title::new(SIZE, Settings::default(), false).with_available_packs(PackSelection {
            husbandry: true,
            ..PackSelection::sandbox_only()
        });
    let mut press = |button| press_btn(&mut adapter, &mut stick, button, &mut title);
    for button in [
        PadButton::South,
        PadButton::DpadLeft,
        PadButton::DpadLeft,
        PadButton::South,
        PadButton::DpadRight,
    ] {
        assert!(press(button).is_empty());
    }
    assert!(matches!(
        &press(PadButton::South)[..],
        [TitleAction::CreateWorld { packs, .. }] if *packs == PackSelection::sandbox_only()
    ));
}
