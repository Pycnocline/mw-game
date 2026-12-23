//! 标题菜单的功能试玩入口：先选类别，再选场景。

use mw_ui::{Button, DrawCmd, DrawList, Key, Settings, Title, TitleAction, TrialGroup, UiEvent};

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
fn trials_appear_only_when_the_host_offers_them() {
    let mut list = DrawList::default();
    Title::new(SIZE, Settings::default(), false).draw(&mut list);
    assert!(!list.texts().any(|x| x == "功能试玩"));

    let groups = vec![
        TrialGroup {
            id: "travel",
            trials: vec!["vehicles"],
        },
        TrialGroup {
            id: "action",
            trials: vec!["blast"],
        },
    ];
    let mut t = Title::new(SIZE, Settings::default(), false).with_trials(groups);
    assert!(click(&mut t, "功能试玩").is_empty());
    let mut list = DrawList::default();
    t.draw(&mut list);
    assert!(!list.texts().any(|x| x == "炸药"), "类别层不平铺场景");
    assert!(click(&mut t, "生物与爆炸").is_empty());
    assert_eq!(
        click(&mut t, "炸药"),
        vec![TitleAction::OpenTrial { id: "blast" }]
    );
    assert_eq!(
        t.event(&UiEvent::Key(Key::Enter)),
        vec![TitleAction::OpenTrial { id: "blast" }]
    );
    // 第一次返回回到类别层，再返回才回主菜单。
    t.event(&UiEvent::Key(Key::Escape));
    let mut list = DrawList::default();
    t.draw(&mut list);
    assert!(list.texts().any(|x| x == "载具与远行"));
    assert!(t.event(&UiEvent::Key(Key::Enter)).is_empty());
    assert_eq!(
        t.event(&UiEvent::Key(Key::Enter)),
        vec![TitleAction::OpenTrial { id: "blast" }]
    );
    t.event(&UiEvent::Key(Key::Escape));
    t.event(&UiEvent::Key(Key::Escape));
    let mut list = DrawList::default();
    t.draw(&mut list);
    assert!(list.texts().any(|x| x == "新建世界"));
}
