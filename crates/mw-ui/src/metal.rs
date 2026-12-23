//! 存储网络窗口共用的金属小部件：钢板面板、铭牌、侧栏按钮、金属按钮、滚动条、数量缩写。
//!
//! 只产出绘制命令，不认识库网。配色见 [`crate::theme`] 里的钢板与青色常量，
//! 画到带外观的 [`DrawList`] 上时随 [`crate::skin::Look`] 自动换色。

use crate::draw::{Align, DrawList, Rect};
use crate::theme::*;
use crate::widgets::ButtonState;

/// 带标题页签的钢板面板：深灰底、亮边、角上的铆钉和顶部的铜橙描线。
pub fn metal_panel(out: &mut DrawList, rect: Rect, title: &str) {
    out.fill(rect, STEEL);
    out.frame(rect, STEEL_DARK, 2.0);
    out.frame(rect.inset(2.0), STEEL_LIGHT, 1.0);
    // 顶部铜橙描线，左侧让给标题页签。
    let line_w = (rect.w - 108.0).max(0.0);
    if line_w > 0.0 {
        out.fill(Rect::new(rect.x + 96.0, rect.y + 3.0, line_w, 2.0), ACCENT);
        out.fill(
            Rect::new(rect.x + 96.0, rect.y + 5.0, line_w, 1.0),
            ACCENT_DIM,
        );
    }
    // 标题页签。
    let tab_w = (rect.w - 8.0).clamp(0.0, 88.0);
    let tab = Rect::new(rect.x + 4.0, rect.y + 4.0, tab_w, 20.0);
    out.fill(tab, STEEL_DARK);
    out.frame(tab, STEEL_LIGHT, 1.0);
    out.text(
        tab.x + 8.0,
        tab.y + (tab.h - (TEXT_SIZE + 1.0)) / 2.0,
        title,
        TEXT_SIZE + 1.0,
        TEXT,
        Align::Left,
    );
    if !out.look.flat() && rect.w >= 24.0 && rect.h >= 24.0 {
        for (cx, cy) in [
            (rect.x + 6.0, rect.bottom() - 9.0),
            (rect.right() - 9.0, rect.bottom() - 9.0),
            (rect.right() - 9.0, rect.y + 7.0),
        ] {
            out.fill(Rect::new(cx, cy, 3.0, 3.0), STEEL_LIGHT);
        }
    }
}

/// 凹进去的格子底：物品格、盘位共用。
pub fn well(out: &mut DrawList, rect: Rect, hover: bool) {
    out.fill(rect, if hover { WELL_HOVER } else { WELL });
    out.frame(rect, if hover { CYAN_DIM } else { STEEL_LIGHT }, 1.0);
}

/// 黄铜铭牌，托着一行标题或读数。
pub fn plate(out: &mut DrawList, rect: Rect, label: &str) {
    out.fill(rect, PLATE);
    out.frame(rect, PLATE_EDGE, 1.0);
    out.text(
        rect.x + 6.0,
        rect.y + (rect.h - (TEXT_SIZE + 1.0)) / 2.0,
        label,
        TEXT_SIZE + 1.0,
        PLATE_TEXT,
        Align::Left,
    );
}

/// 左侧栏的方形按钮，`on` 表示当前选中。
pub fn side_button(out: &mut DrawList, rect: Rect, glyph: &str, hover: bool, on: bool) {
    let bg = if on {
        PANEL_LIGHT
    } else if hover {
        WELL_HOVER
    } else {
        STEEL
    };
    let border = if on {
        CYAN
    } else if hover {
        CYAN_DIM
    } else {
        STEEL_LIGHT
    };
    let width = if on {
        2.0
    } else if out.look.flat() {
        1.0
    } else {
        2.0
    };
    out.fill(rect, bg);
    out.frame(rect, border, width);
    out.text(
        rect.x + rect.w / 2.0,
        rect.y + (rect.h - TITLE_SIZE) / 2.0,
        glyph,
        TITLE_SIZE,
        if on { CYAN } else { TEXT },
        Align::Center,
    );
}

/// 与钢板面板风格一致的按钮，供库网/下单/样板等窗口复用，自动适配四种外观。
pub fn metal_button(out: &mut DrawList, rect: Rect, label: &str, hover: bool, enabled: bool) {
    metal_button_state(
        out,
        rect,
        label,
        ButtonState {
            hover,
            enabled,
            ..ButtonState::default()
        },
    );
}

/// 带完整交互态（悬停/按下/选中/禁用）的金属按钮。
pub fn metal_button_state(out: &mut DrawList, rect: Rect, label: &str, state: ButtonState) {
    let active_press = state.pressed && state.enabled;
    let active_hover = state.hover && state.enabled;
    let bg = if !state.enabled {
        WELL
    } else if active_press {
        STEEL_DARK
    } else if state.active {
        PANEL_LIGHT
    } else if active_hover {
        WELL_HOVER
    } else {
        STEEL
    };
    let border = if !state.enabled {
        STEEL_DARK
    } else if active_press || state.active {
        CYAN
    } else if active_hover {
        CYAN_DIM
    } else {
        STEEL_LIGHT
    };
    let width = if active_press || state.active {
        2.0
    } else if out.look.flat() {
        1.0
    } else {
        2.0
    };
    out.fill(rect, bg);
    out.frame(rect, border, width);
    let fg = if !state.enabled {
        TEXT_DIM
    } else if state.active || active_press {
        CYAN
    } else {
        TEXT
    };
    let dy = if active_press { 1.0 } else { 0.0 };
    out.text(
        rect.x + rect.w / 2.0,
        rect.y + (rect.h - TITLE_SIZE) / 2.0 + dy,
        label,
        TITLE_SIZE,
        fg,
        Align::Center,
    );
}

/// 竖向滚动条：`first` 与 `total` 以及 `visible` 都按行计。
pub fn scrollbar(out: &mut DrawList, track: Rect, first: usize, total: usize, visible: usize) {
    out.fill(track, WELL);
    out.frame(track, STEEL_LIGHT, 1.0);
    if total <= visible || total == 0 || track.h <= 0.0 || track.w <= 0.0 {
        return;
    }
    let frac = (visible as f32 / total as f32).clamp(0.0, 1.0);
    let h = (track.h * frac).max(14.0).min(track.h);
    let span = track.h - h;
    let max_first = total - visible;
    let at = span * first.min(max_first) as f32 / max_first as f32;
    let inset = if track.w >= 4.0 { 1.0 } else { 0.0 };
    let thumb = Rect::new(track.x + inset, track.y + at, track.w - 2.0 * inset, h);
    out.fill(thumb, STEEL_LIGHT);
    out.frame(thumb, CYAN_DIM, 1.0);
}

/// 数量缩写：不到一千写全，之后 1.2K、3.4M。
pub fn short_count(n: u64) -> String {
    let (div, unit) = match n {
        0..=999 => return n.to_string(),
        1_000..=999_999 => (1_000.0, "K"),
        1_000_000..=999_999_999 => (1_000_000.0, "M"),
        1_000_000_000..=999_999_999_999 => (1_000_000_000.0, "G"),
        _ => (1_000_000_000_000.0, "T"),
    };
    let v = n as f64 / div;
    if v >= 100.0 {
        format!("{v:.0}{unit}")
    } else {
        let s = format!("{v:.1}");
        format!("{}{unit}", s.strip_suffix(".0").unwrap_or(&s))
    }
}

/// 带千位分隔的完整数字，提示框里用。
pub fn grouped(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::DrawCmd;
    use crate::skin::Look;

    #[test]
    fn counts_are_abbreviated_and_grouped() {
        assert_eq!(short_count(999), "999");
        assert_eq!(short_count(1_000), "1K");
        assert_eq!(short_count(1_500), "1.5K");
        assert_eq!(short_count(44_000), "44K");
        assert_eq!(short_count(250_000), "250K");
        assert_eq!(short_count(500_000_000_000), "500G");
        assert_eq!(short_count(2_500_000_000_000), "2.5T");
        assert_eq!(short_count(3_400_000), "3.4M");
        assert_eq!(grouped(1_005), "1,005");
        assert_eq!(grouped(16_000), "16,000");
        assert_eq!(grouped(12), "12");
    }

    #[test]
    fn metal_widgets_adapt_to_look() {
        let p = Look::Light.palette().unwrap();
        let mut out = DrawList {
            look: Look::Light,
            ..Default::default()
        };
        let r = Rect::new(0.0, 0.0, 120.0, 24.0);
        plate(&mut out, r, "状态");
        metal_button(&mut out, r, "确定", true, true);
        let before_scroll = out.cmds.len();
        scrollbar(&mut out, Rect::new(0.0, 0.0, 6.0, 10.0), 0, 20, 5);
        assert!(out
            .cmds
            .iter()
            .any(|c| matches!(c, DrawCmd::Fill { color, .. } if *color == p.plate)));
        assert!(out
            .cmds
            .iter()
            .any(|c| matches!(c, DrawCmd::Fill { color, .. } if *color == p.well_hover)));
        assert!(out.cmds.iter().all(|c| match c {
            DrawCmd::Fill { color, .. } => *color != STEEL && *color != WELL,
            _ => true,
        }));
        assert!(out.cmds[before_scroll..].iter().all(|c| match c {
            DrawCmd::Fill { rect, .. } => rect.h <= 10.0 && rect.w >= 0.0,
            _ => true,
        }));
    }

    #[test]
    fn narrow_metal_panel_never_emits_negative_width() {
        let mut out = DrawList::default();
        metal_panel(&mut out, Rect::new(0.0, 0.0, 60.0, 40.0), "窄");
        assert!(out.cmds.iter().all(|c| match c {
            DrawCmd::Fill { rect, .. } | DrawCmd::Frame { rect, .. } => {
                rect.w >= 0.0 && rect.h >= 0.0
            }
            _ => true,
        }));
    }
}
