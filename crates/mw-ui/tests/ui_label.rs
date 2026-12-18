use mw_items::PlayerInv;
use mw_ui::{
    Button, Data, DrawList, Key, Screen, Settings, TagChoice, TagPalette, Ui, UiAction, UiEvent,
};
mod common;
use common::*;

fn palette() -> TagPalette {
    TagPalette {
        icons: 12,
        colors: vec![[200, 60, 60], [60, 160, 90], [60, 90, 200]],
    }
}

fn start(name: &str) -> (Ui, PlayerInv) {
    let mut ui = Ui::new(SIZE, Settings::default());
    ui.open_label(
        TagChoice {
            tag: 7,
            name: name.into(),
            ..Default::default()
        },
        palette(),
        4,
    );
    (ui, PlayerInv::new())
}

fn send(ui: &mut Ui, p: &mut PlayerInv, ev: UiEvent) -> Vec<UiAction> {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    ui.event(&ev, &d, p, None)
}

#[test]
fn typing_is_capped_and_applied_with_enter() {
    let (mut ui, mut p) = start("ab");
    for c in "cdef".chars() {
        send(&mut ui, &mut p, UiEvent::Char(c));
    }
    send(&mut ui, &mut p, UiEvent::Key(Key::Backspace));
    send(&mut ui, &mut p, UiEvent::Char('z'));
    let acts = send(&mut ui, &mut p, UiEvent::Key(Key::Enter));
    let want = TagChoice {
        tag: 7,
        name: "abcz".into(),
        icon: None,
        color: None,
    };
    assert_eq!(acts, vec![UiAction::ApplyTag(want), UiAction::Closed]);
}

#[test]
fn escape_cancels_without_applying() {
    let (mut ui, mut p) = start("x");
    let acts = send(&mut ui, &mut p, UiEvent::Key(Key::Escape));
    assert_eq!(acts, vec![UiAction::Closed]);
}

#[test]
fn long_initial_name_is_trimmed_and_screen_draws() {
    let (ui, p) = start("abcdefgh");
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let mut list = DrawList::default();
    ui.draw(&d, &p, None, &mut list);
    let texts: Vec<_> = list.texts().map(str::to_owned).collect();
    assert!(texts.iter().any(|t| t == "abcd_"));
    assert!(texts.iter().any(|t| t == "4/4"));
    for t in ["图标", "颜色", "应用", "取消"] {
        assert!(texts.iter().any(|x| x == t), "缺少 {t}");
    }
    assert!(matches!(ui.screen, Screen::Label(_)));
}

#[test]
fn clicking_buttons_applies_or_cancels() {
    let (mut ui, mut p) = start("a");
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let mut list = DrawList::default();
    ui.draw(&d, &p, None, &mut list);
    let at = |label: &str| {
        list.cmds
            .iter()
            .find_map(|c| match c {
                mw_ui::DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, *y + 6.0)),
                _ => None,
            })
            .unwrap()
    };
    let (x, y) = at("取消");
    send(&mut ui, &mut p, UiEvent::Move { x, y });
    let press = UiEvent::Press {
        button: Button::Left,
        shift: false,
    };
    assert_eq!(send(&mut ui, &mut p, press), vec![UiAction::Closed]);
}
