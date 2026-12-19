use super::action::{ConnectMode, TitleAction};
use super::connect::ConnectPage;
use crate::draw::{DrawCmd, DrawList};
use crate::input::{Button, Key, UiEvent};

fn type_text(page: &mut ConnectPage, s: &str) {
    for c in s.chars() {
        page.event(&UiEvent::Char(c));
    }
}

#[test]
fn connect_page_masks_ticket_and_submits_action() {
    let mut p = ConnectPage::new((800.0, 600.0));
    assert!(p.event(&UiEvent::Key(Key::Enter)).0.is_empty());
    assert_eq!(p.error_key, Some("ui.title.connect_err_addr"));

    type_text(&mut p, "127.0.0.1:4433");
    p.event(&UiEvent::Key(Key::Tab));
    type_text(&mut p, "server.local");
    p.event(&UiEvent::Key(Key::Tab));
    type_text(&mut p, "secret_ticket_hex");

    let mut list = DrawList::default();
    p.draw(&mut list);
    let texts: Vec<String> = list
        .cmds
        .into_iter()
        .filter_map(|c| match c {
            DrawCmd::Text { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert!(!texts.iter().any(|t| t.contains("secret_ticket_hex")));
    assert!(texts.iter().any(|t| t.contains("*****")));

    let mr = p.mode_rect();
    p.event(&UiEvent::Move {
        x: mr.x + 5.0,
        y: mr.y + 5.0,
    });
    p.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    assert_eq!(p.mode, ConnectMode::Quic);

    let (actions, close) = p.event(&UiEvent::Key(Key::Enter));
    assert!(!close);
    assert_eq!(
        actions,
        vec![TitleAction::ConnectServer {
            addr: "127.0.0.1:4433".into(),
            trust: "server.local".into(),
            ticket: "secret_ticket_hex".into(),
            mode: ConnectMode::Quic,
        }]
    );
}
