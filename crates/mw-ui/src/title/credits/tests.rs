//! 致谢页单元测试。

use super::*;

#[test]
fn links_become_their_text_and_long_lines_wrap() {
    assert_eq!(plain("- [甲](u)（乙）、[丙](v)：丁"), "- 甲（乙）、丙：丁");
    let lines = layout("# 标题\n\n## 一\n\n- [ab cd](u) efgh", 56.0);
    assert_eq!(lines[0], (Kind::Heading, "一".to_string()));
    assert!(lines.iter().skip(2).all(|(_, l)| l.len() <= 9), "{lines:?}");
}

#[test]
fn last_line_is_reachable_and_escape_closes() {
    let mut page = CreditsPage::new((520.0, 340.0));
    for _ in 0..1000 {
        page.event(&UiEvent::Scroll(1));
    }
    assert_eq!(page.scroll + page.visible(), page.lines.len());
    assert!(page.event(&UiEvent::Key(Key::Escape)));
    assert_eq!(page.take_sounds(), vec![UiSound::Back]);
}

#[test]
fn license_texts_open_from_the_button_and_reset_to_the_list() {
    let mut page = CreditsPage::new((720.0, 480.0));
    let list = page.lines.len();
    let r = page.toggle_rect();
    page.event(&UiEvent::Move {
        x: r.x + 1.0,
        y: r.y + 1.0,
    });
    assert!(!page.event(&UiEvent::Press {
        button: Button::Left,
        shift: false
    }));
    assert_eq!(page.take_sounds(), vec![UiSound::Tab]);
    assert!(page.lines.iter().any(|(_, l)| l.contains("Apache License")));
    page.event(&UiEvent::Key(Key::NextPage));
    assert_eq!(page.scroll, page.visible());
    page.reset();
    assert_eq!((page.lines.len(), page.scroll), (list, 0));
}
