//! 验证库网终端滚轮方向与其他界面一致：正值向下滚，负值向上滚，并在边界处夹紧。

use mw_ui::{Button, UiAction, UiEvent, VaultRow, VaultScreen};

const ROW0: (f32, f32) = (230.0, 210.0);

fn screen_with(count: u32) -> VaultScreen {
    let rows = (0..count)
        .map(|key| VaultRow {
            key,
            fluid: false,
            name: format!("物{key}"),
            count: 5,
            craftable: false,
        })
        .collect();
    VaultScreen::new((800.0, 600.0), rows)
}

fn top_key(s: &mut VaultScreen) -> u32 {
    s.event(&UiEvent::Move {
        x: ROW0.0,
        y: ROW0.1,
    });
    let actions = s.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    match actions.as_slice() {
        [UiAction::VaultTake { key, .. }] => *key,
        other => panic!("unexpected actions: {other:?}"),
    }
}

#[test]
fn positive_scroll_moves_down_and_negative_scroll_moves_up() {
    let mut s = screen_with(25);
    assert_eq!(top_key(&mut s), 0);

    s.event(&UiEvent::Scroll(4));
    assert_eq!(top_key(&mut s), 4);

    s.event(&UiEvent::Scroll(2));
    assert_eq!(top_key(&mut s), 6);

    s.event(&UiEvent::Scroll(-3));
    assert_eq!(top_key(&mut s), 3);

    s.event(&UiEvent::Scroll(-10));
    assert_eq!(top_key(&mut s), 0, "向上滚到顶后应停在 0");
}

#[test]
fn scroll_clamps_to_bounds_and_handles_extreme_values() {
    let mut s = screen_with(25);
    s.event(&UiEvent::Scroll(100));
    assert_eq!(top_key(&mut s), 15, "25 行、可视 10 行时最大偏移应为 15");

    s.event(&UiEvent::Scroll(i32::MAX));
    assert_eq!(top_key(&mut s), 15);

    s.event(&UiEvent::Scroll(i32::MIN));
    assert_eq!(top_key(&mut s), 0);

    let mut short = screen_with(5);
    short.event(&UiEvent::Scroll(5));
    assert_eq!(top_key(&mut short), 0, "不足一页时滚轮不改变首行");
    short.event(&UiEvent::Scroll(-5));
    assert_eq!(top_key(&mut short), 0);
}
