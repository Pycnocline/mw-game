use mw_ui::{Button, DrawCmd, DrawList, Settings, Title, TitleAction, UiEvent};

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
    assert_eq!(click(&mut t, "新建世界"), vec![TitleAction::NewWorld]);
    assert_eq!(click(&mut t, "继续游戏"), vec![TitleAction::Continue]);
    assert_eq!(click(&mut t, "退出游戏"), vec![TitleAction::Exit]);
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
