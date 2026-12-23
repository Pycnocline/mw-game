//! 标题/世界管理/设置/菜单的视觉打磨与语义音效单元测试。

use super::manage_types::{WorldEntry, WorldHealthBadge};
use super::{Title, TitleAction};
use crate::draw::{DrawCmd, DrawList};
use crate::input::{Button, Key, UiEvent};
use crate::menu::Menu;
use crate::settings::Settings;
use crate::skin::Look;
use crate::ui_audio::UiSound;

fn sample_worlds(n: usize) -> Vec<WorldEntry> {
    (0..n)
        .map(|i| WorldEntry {
            slug: format!("world-{i}"),
            display_name: format!("世界 {i}"),
            seed: Some(i as i64),
            health: WorldHealthBadge::Healthy,
            backup_count: 1,
            backups: vec!["b1".into()],
        })
        .collect()
}

#[test]
fn title_click_confirm_and_disabled_emit_expected_sounds_once() {
    let mut t = Title::new((1280.0, 800.0), Settings::default(), false);
    let mut list = DrawList::default();
    t.draw(&mut list);
    assert!(t.take_sounds().is_empty(), "绘制不得发声");

    let cont = t.row(1);
    t.event(&UiEvent::Move {
        x: cont.x + 4.0,
        y: cont.y + 4.0,
    });
    assert!(t.take_sounds().is_empty(), "悬停不得发声");

    // 无存档时点“继续”应发 Denied 且不发动作。
    let actions = t.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    assert!(actions.is_empty());
    assert_eq!(t.take_sounds(), vec![UiSound::Denied]);

    // 释放按键不得再发声。
    t.event(&UiEvent::Release {
        button: Button::Left,
    });
    assert!(t.take_sounds().is_empty(), "释放不得发声");

    // 有存档后回车只发一次 Click。
    t.set_worlds(sample_worlds(1));
    let actions = t.event(&UiEvent::Key(Key::Enter));
    assert_eq!(actions, vec![TitleAction::Continue]);
    assert_eq!(t.take_sounds(), vec![UiSound::Click]);
}

#[test]
fn manage_draw_fits_narrow_viewports_and_draws_scrollbar_over_five_worlds() {
    for size in [(320.0, 480.0), (480.0, 360.0), (800.0, 480.0)] {
        let mut t = Title::new(size, Settings::default(), true).with_worlds(sample_worlds(8));
        t.in_manage = true;
        let p = t.manage.panel_rect();
        assert!(
            p.x >= 0.0 && p.right() <= size.0,
            "越界 x: {p:?} / {size:?}"
        );
        assert!(
            p.y >= 0.0 && p.bottom() <= size.1,
            "越界 y: {p:?} / {size:?}"
        );
        let mut list = DrawList {
            look: Look::Light,
            ..Default::default()
        };
        t.draw(&mut list);
        assert!(
            list.cmds.iter().any(|c| match c {
                DrawCmd::Fill { rect, .. } => rect.w == 6.0 && rect.h > 40.0,
                _ => false,
            }),
            "超过 5 个世界应绘制滚动条"
        );
    }
}

#[test]
fn menu_hides_keyboard_hint_on_narrow_viewport() {
    let mut narrow = Menu::new((420.0, 640.0), Settings::default());
    let mut out_narrow = DrawList::default();
    narrow.draw(&mut out_narrow);
    let hint = crate::keybinds::function_hint(&Settings::default().keys);
    assert!(
        !out_narrow
            .cmds
            .iter()
            .any(|c| matches!(c, DrawCmd::Text { text, .. } if text == &hint)),
        "窄屏应隐藏纯键盘功能键提示"
    );

    let wide = Menu::new((960.0, 640.0), Settings::default());
    let mut out_wide = DrawList::default();
    wide.draw(&mut out_wide);
    assert!(
        out_wide
            .cmds
            .iter()
            .any(|c| matches!(c, DrawCmd::Text { text, .. } if text == &hint)),
        "宽屏应显示功能键提示"
    );

    // 暂停菜单 Esc 仅发出一次 Back。
    let actions = narrow.event(&UiEvent::Key(Key::Escape));
    assert_eq!(actions, vec![crate::UiAction::Closed]);
    assert_eq!(narrow.take_sounds(), vec![UiSound::Back]);
}
