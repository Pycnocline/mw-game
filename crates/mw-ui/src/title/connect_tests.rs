use super::action::{ConnectMode, TitleAction};
use super::connect::ConnectPage;
use crate::draw::{DrawCmd, DrawList};
use crate::input::{Button, Key, UiEvent};

fn type_text(page: &mut ConnectPage, s: &str) {
    for c in s.chars() {
        page.event(&UiEvent::Char(c));
    }
}

fn texts(page: &ConnectPage) -> Vec<String> {
    let mut list = DrawList::default();
    page.draw(&mut list);
    list.cmds
        .into_iter()
        .filter_map(|c| match c {
            DrawCmd::Text { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

fn enter(password: &str, register: bool) -> TitleAction {
    TitleAction::ConnectServer {
        addr: "127.0.0.1".into(),
        name: "林间".into(),
        password: password.into(),
        invite: String::new(),
        register,
        mode: ConnectMode::Auto,
    }
}

fn click(page: &mut ConnectPage, r: crate::draw::Rect) {
    page.event(&UiEvent::Move {
        x: r.x + 5.0,
        y: r.y + 5.0,
    });
    page.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
}

#[test]
fn protocol_is_under_advanced_and_follows_the_server() {
    let mut p = ConnectPage::new((800.0, 600.0));
    p.remember("127.0.0.1", "林间");
    p.modes = vec![("127.0.0.1".into(), ConnectMode::Tcp)];
    p.reset();
    let mode_of = |p: &mut ConnectPage| match p.event(&UiEvent::Key(Key::Enter)).0.pop() {
        Some(TitleAction::ConnectServer { mode, .. }) => mode,
        other => panic!("{other:?}"),
    };
    assert_eq!(mode_of(&mut p), ConnectMode::Tcp);
    let [toggle, mode] = p.advanced_buttons();
    click(&mut p, mode);
    assert_eq!(mode_of(&mut p), ConnectMode::Auto);
    // 回到自动后按钮收起，要从“高级设置”打开才能再点。
    click(&mut p, mode);
    assert_eq!(mode_of(&mut p), ConnectMode::Auto);
    click(&mut p, toggle);
    click(&mut p, mode);
    assert_eq!(mode_of(&mut p), ConnectMode::Quic);
}

#[test]
fn login_page_masks_password_and_offers_register() {
    let mut p = ConnectPage::new((800.0, 600.0));
    assert!(p.event(&UiEvent::Key(Key::Enter)).0.is_empty());
    assert_eq!(p.error_key, Some("ui.title.connect_err_addr"));
    type_text(&mut p, "127.0.0.1");
    p.event(&UiEvent::Key(Key::Tab));
    type_text(&mut p, "林间");
    assert!(p.event(&UiEvent::Key(Key::Enter)).0.is_empty());
    assert_eq!(p.error_key, Some("ui.title.connect_err_password"));
    type_text(&mut p, "secret-1");
    let shown = texts(&p);
    assert!(!shown.iter().any(|t| t.contains("secret")));
    assert!(shown.iter().any(|t| t.contains("********")));
    assert_eq!(
        p.event(&UiEvent::Key(Key::Enter)).0,
        [enter("secret-1", false)]
    );

    let register = p.buttons()[1];
    p.event(&UiEvent::Move {
        x: register.x + 5.0,
        y: register.y + 5.0,
    });
    let pressed = p.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    assert_eq!(pressed.0, [enter("secret-1", true)]);
}

#[test]
fn remembered_account_enters_without_a_password() {
    let mut p = ConnectPage::new((800.0, 600.0));
    p.remember("127.0.0.1", "林间");
    p.reset();
    assert_eq!(p.event(&UiEvent::Key(Key::Enter)).0, [enter("", false)]);
    // 换了账号名就不能再用记住的登录。
    p.event(&UiEvent::Key(Key::Tab));
    p.event(&UiEvent::Key(Key::Tab));
    p.event(&UiEvent::Key(Key::Tab));
    type_text(&mut p, "x");
    assert!(p.event(&UiEvent::Key(Key::Enter)).0.is_empty());
}
