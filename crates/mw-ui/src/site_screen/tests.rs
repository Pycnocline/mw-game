//! 站点页的排版、滚动与按钮。

use super::*;

fn click(s: &mut SiteScreen, r: Rect) -> Vec<UiAction> {
    s.event(&UiEvent::Move {
        x: r.x + 1.0,
        y: r.y + 1.0,
    });
    s.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    })
}

#[test]
fn long_pages_fit_the_screen_and_scroll() {
    let rows: Vec<String> = (0..40).map(|i| i.to_string()).collect();
    let new = || SiteScreen::new((800.0, 600.0), "t".into(), rows.clone(), Vec::new());
    let mut s = new();
    assert!(s.rect.h <= 600.0 && s.shown < 40);
    s.event(&UiEvent::Scroll(100));
    assert_eq!(s.first, 40 - s.shown);
    let mut again = new();
    again.keep_pointer(&s);
    assert_eq!(again.first, s.first);
    s.event(&UiEvent::Key(Key::Up));
    assert_eq!(s.first, 39 - s.shown);
}

#[test]
fn a_big_diagram_never_pushes_the_buttons_off_screen() {
    let layer = |n: u32| Layer {
        label: n.to_string(),
        width: 41,
        depth: 21,
        cells: Vec::new(),
    };
    for (rows, layers) in [(20, 1), (20, 12), (2, 12), (0, 1)] {
        let rows = vec!["r".to_string(); rows];
        let mut s = SiteScreen::new((1280.0, 720.0), "t".into(), rows, vec!["a".into()]);
        s.set_layers((0..layers).map(layer).collect());
        let close = s.button_rect(1);
        assert!(close.bottom() <= s.rect.bottom() && s.rect.bottom() <= 720.0);
        assert!(s.button_rect(0).y >= s.rows_bottom());
    }
}

#[test]
fn buttons_report_their_index_and_the_last_one_closes() {
    let mut s = SiteScreen::new(
        (800.0, 600.0),
        "t".into(),
        vec!["r".into()],
        vec!["a".into(), "b".into()],
    );
    let (second, close) = (s.button_rect(1), s.button_rect(2));
    assert_eq!(click(&mut s, second), [UiAction::SitePress(1)]);
    assert_eq!(click(&mut s, close), [UiAction::Closed]);
}

#[test]
fn many_buttons_take_two_columns_and_stay_on_screen() {
    let buttons: Vec<String> = (0..25).map(|i| i.to_string()).collect();
    let mut s = SiteScreen::new((1280.0, 720.0), "t".into(), vec!["r".into(); 7], buttons);
    let close = s.button_rect(25);
    assert!(close.y + close.h <= 720.0);
    let (left, right) = (s.button_rect(0), s.button_rect(1));
    assert!(left.y == right.y && right.x > left.x + left.w);
    assert!(close.w > left.w);
    let last = s.button_rect(24);
    assert_eq!(click(&mut s, last), [UiAction::SitePress(24)]);
    assert_eq!(click(&mut s, close), [UiAction::Closed]);
}
