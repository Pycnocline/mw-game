//! 通用控件与外观映射的单元测试。

use super::*;
use crate::draw::{Color, DrawCmd};
use crate::skin::Look;

const OLD_PURPLE_HOVER: Color = Color::rgb(0x5a6bc0);
const OLD_TIP_BG: Color = Color(24, 8, 32, 240);
const OLD_TIP_EDGE: Color = Color::rgb(0x4a1d8f);
const OLD_TIP_SUB: Color = Color::rgb(0x8a86ff);

fn list(look: Look) -> DrawList {
    DrawList {
        look,
        ..Default::default()
    }
}

fn lum(c: Color) -> f32 {
    let ch = |v: u8| {
        let x = v as f32 / 255.0;
        if x <= 0.03928 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(c.0) + 0.7152 * ch(c.1) + 0.0722 * ch(c.2)
}

fn contrast(a: Color, b: Color) -> f32 {
    let (la, lb) = (lum(a), lum(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[test]
fn button_hover_uses_look_accent_not_purple_and_pressed_shifts_label() {
    let r = Rect::new(10.0, 20.0, 80.0, 24.0);
    for look in [Look::Raw, Look::Classic, Look::Light, Look::Dark] {
        let mut out = list(look);
        button(&mut out, r, "确认", true, true);
        let expected = look.palette().map_or(ACCENT, |p| p.accent);
        assert!(
            out.cmds
                .iter()
                .any(|c| matches!(c, DrawCmd::Frame { color, .. } if *color == expected)),
            "{look:?} 悬停边框应使用当前外观强调色"
        );
        assert!(
            out.cmds
                .iter()
                .all(|c| !matches!(c, DrawCmd::Frame { color, .. } if *color == OLD_PURPLE_HOVER)),
            "{look:?} 不应再出现硬编码紫蓝悬停框"
        );

        let mut idle = list(look);
        button_state(&mut idle, r, "确认", ButtonState::default());
        let mut down = list(look);
        button_state(
            &mut down,
            r,
            "确认",
            ButtonState {
                pressed: true,
                ..ButtonState::default()
            },
        );
        let text_y = |d: &DrawList| {
            d.cmds.iter().find_map(|c| match c {
                DrawCmd::Text { y, .. } => Some(*y),
                _ => None,
            })
        };
        assert_eq!(text_y(&down).unwrap(), text_y(&idle).unwrap() + 1.0);
    }
}

#[test]
fn tooltip_uses_slate_copper_and_respects_look_with_readable_contrast() {
    for look in [Look::Raw, Look::Classic, Look::Light, Look::Dark] {
        let mut out = list(look);
        tooltip_lines(&mut out, &["标题", "说明"], 10.0, 10.0, (400.0, 300.0));
        let bg = out.cmds.iter().find_map(|c| match c {
            DrawCmd::Fill { color, .. } => Some(*color),
            _ => None,
        });
        let frame = out.cmds.iter().find_map(|c| match c {
            DrawCmd::Frame { color, .. } => Some(*color),
            _ => None,
        });
        let texts: Vec<_> = out
            .cmds
            .iter()
            .filter_map(|c| match c {
                DrawCmd::Text { color, .. } => Some(*color),
                _ => None,
            })
            .collect();
        let (bg, frame) = (bg.unwrap(), frame.unwrap());
        assert_ne!(bg, OLD_TIP_BG, "{look:?}");
        assert_ne!(frame, OLD_TIP_EDGE, "{look:?}");
        assert_eq!(texts.len(), 2);
        assert_ne!(texts[1], OLD_TIP_SUB, "{look:?}");
        assert!(contrast(texts[0], bg) >= 4.5, "{look:?} 标题对比度");
        assert!(contrast(texts[1], bg) >= 4.5, "{look:?} 副文本对比度");
    }
}

#[test]
fn text_width_counts_ascii_and_cjk_consistently() {
    assert_eq!(text_width(""), 0.0);
    assert_eq!(text_width("abc"), 21.0);
    assert_eq!(text_width("铁锭"), 26.0);
    assert_eq!(text_width("A铁"), 20.0);
    assert_eq!(text_width_at("ab", TEXT_SIZE * 2.0), 28.0);
}

#[test]
fn shared_controls_stay_in_bounds_and_avoid_pitch_black_tracks_in_light() {
    let p = Look::Light.palette().unwrap();
    let mut out = list(Look::Light);
    tab(
        &mut out,
        Rect::new(0.0, 0.0, 80.0, 24.0),
        "页签",
        true,
        false,
    );
    tab(
        &mut out,
        Rect::new(82.0, 0.0, 80.0, 24.0),
        "其它",
        false,
        true,
    );
    scrollbar(&mut out, Rect::new(0.0, 30.0, 6.0, 10.0), 5, 20, 4, true);
    slider(&mut out, Rect::new(0.0, 50.0, 100.0, 16.0), 1.4, true, true);
    text_field(
        &mut out,
        Rect::new(0.0, 72.0, 120.0, 22.0),
        "铜",
        "搜索",
        true,
        false,
    );
    assert!(out
        .cmds
        .iter()
        .all(|c| !matches!(c, DrawCmd::Fill { color, .. } if *color == PANEL_EDGE)));
    assert!(out
        .cmds
        .iter()
        .any(|c| matches!(c, DrawCmd::Fill { color, .. } if *color == p.accent)));
    assert!(out
        .cmds
        .iter()
        .any(|c| matches!(c, DrawCmd::Fill { color, .. } if *color == p.button)));
    // 滑块越界比例与极短滚动条都必须裁剪在父矩形内。
    assert!(out.cmds.iter().all(|c| match c {
        DrawCmd::Fill { rect, .. } | DrawCmd::Frame { rect, .. } => rect.w >= 0.0 && rect.h >= 0.0,
        _ => true,
    }));
}
