//! 性能测试页单元测试。

use super::*;

const SIZE: (f32, f32) = (960.0, 600.0);

fn click(screen: &mut PerfScreen, i: usize) -> Option<PerfAction> {
    let r = screen.button_rect(SIZE, i);
    let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    screen.event(SIZE, &UiEvent::Move { x, y });
    screen.event(
        SIZE,
        &UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
    )
}

#[test]
fn buttons_follow_the_view_and_escape_cancels_only_a_run() {
    let mut s = PerfScreen::default();
    assert_eq!(click(&mut s, 0), Some(PerfAction::Quick));
    assert_eq!(s.take_sounds(), vec![UiSound::Click]);
    assert_eq!(click(&mut s, 2), Some(PerfAction::Back));
    assert_eq!(s.take_sounds(), vec![UiSound::Back]);
    let esc = UiEvent::Key(Key::Escape);
    assert_eq!(s.event(SIZE, &esc), Some(PerfAction::Back));
    assert_eq!(s.take_sounds(), vec![UiSound::Back]);
    s.view = PerfView::Running {
        done: 0.5,
        status: String::new(),
    };
    assert_eq!(click(&mut s, 0), Some(PerfAction::Cancel));
    assert_eq!(s.event(SIZE, &esc), Some(PerfAction::Cancel));
    assert_eq!(s.take_sounds(), vec![UiSound::Back, UiSound::Back]);
}

#[test]
fn the_longest_table_fits_the_smallest_window() {
    let row = PerfRow {
        label: String::new(),
        values: Vec::new(),
    };
    let s = PerfScreen {
        view: PerfView::Done {
            adapter: String::new(),
            columns: Vec::new(),
            rows: vec![row; 16],
        },
        ..PerfScreen::default()
    };
    assert!(s.panel_rect(SIZE).h <= SIZE.1);
}

#[test]
fn hover_and_draw_emit_no_sounds() {
    let mut s = PerfScreen::default();
    let r = s.button_rect(SIZE, 0);
    s.event(
        SIZE,
        &UiEvent::Move {
            x: r.x + 2.0,
            y: r.y + 2.0,
        },
    );
    let mut out = DrawList::default();
    s.draw(SIZE, &Settings::default(), &mut out);
    assert!(s.take_sounds().is_empty());
}
