//! 标签选择页的焦点环与音效测试。

use super::*;
use crate::draw::DrawCmd;

#[test]
fn selected_icon_draws_focus_ring_and_toggles_emit_sounds() {
    let mut s = LabelScreen::new(
        (800.0, 600.0),
        TagChoice::default(),
        TagPalette {
            icons: 4,
            colors: vec![[200, 80, 40]],
        },
        12,
    );
    let cell = s.icon_cells()[0];
    s.event(&UiEvent::Move {
        x: cell.x + 2.0,
        y: cell.y + 2.0,
    });
    s.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    assert_eq!(s.take_sounds(), [UiSound::Toggle(true)]);
    let mut out = DrawList::default();
    s.draw(&mut out);
    assert!(out.cmds.iter().any(|c| matches!(
        c,
        DrawCmd::Frame { rect, color, .. } if *rect == cell && *color == ACCENT
    )));
    s.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    assert_eq!(s.take_sounds(), [UiSound::Toggle(false)]);
    assert_eq!(s.event(&UiEvent::Key(Key::Escape)), [UiAction::Closed]);
    assert_eq!(s.take_sounds(), [UiSound::Back]);
}
