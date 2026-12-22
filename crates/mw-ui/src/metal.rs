//! 存储网络窗口共用的金属小部件：钢板面板、铭牌、侧栏按钮、滚动条、数量缩写。
//!
//! 只产出绘制命令，不认识库网。配色见 [`crate::theme`] 里的钢板与青色常量。

use crate::draw::{Align, Color, DrawList, Rect};
use crate::theme::*;

/// 带标题页签的钢板面板：深灰底、亮边、角上的铆钉和顶部的铜橙描线。
pub fn metal_panel(out: &mut DrawList, rect: Rect, title: &str) {
    out.fill(rect, STEEL);
    out.frame(rect, STEEL_DARK, 2.0);
    out.frame(rect.inset(2.0), STEEL_LIGHT, 1.0);
    // 顶部铜橙描线，左侧让给标题页签。
    out.fill(
        Rect::new(rect.x + 96.0, rect.y + 3.0, rect.w - 108.0, 2.0),
        ACCENT,
    );
    out.fill(
        Rect::new(rect.x + 96.0, rect.y + 5.0, rect.w - 108.0, 1.0),
        ACCENT_DIM,
    );
    // 标题页签。
    let tab = Rect::new(rect.x + 4.0, rect.y + 4.0, 88.0, 20.0);
    out.fill(tab, STEEL_DARK);
    out.frame(tab, STEEL_LIGHT, 1.0);
    out.text(
        tab.x + 8.0,
        tab.y + 3.0,
        title,
        TEXT_SIZE + 1.0,
        TEXT,
        Align::Left,
    );
    for (cx, cy) in [
        (rect.x + 6.0, rect.bottom() - 9.0),
        (rect.right() - 9.0, rect.bottom() - 9.0),
        (rect.right() - 9.0, rect.y + 7.0),
    ] {
        out.fill(Rect::new(cx, cy, 3.0, 3.0), STEEL_LIGHT);
    }
}

/// 凹进去的格子底：物品格、盘位共用。
pub fn well(out: &mut DrawList, rect: Rect, hover: bool) {
    out.fill(rect, if hover { WELL_HOVER } else { WELL });
    out.frame(rect, if hover { CYAN_DIM } else { STEEL_LIGHT }, 1.0);
}

/// 金黄色铭牌，托着一行标题或读数。
pub fn plate(out: &mut DrawList, rect: Rect, label: &str) {
    out.fill(rect, Color::rgb(0x8a7a4c));
    out.frame(rect, Color::rgb(0xc9b878), 1.0);
    out.text(
        rect.x + 6.0,
        rect.y + 4.0,
        label,
        TEXT_SIZE + 1.0,
        Color::rgb(0xf4ecd0),
        Align::Left,
    );
}

/// 左侧栏的方形按钮，`on` 表示当前选中。
pub fn side_button(out: &mut DrawList, rect: Rect, glyph: &str, hover: bool, on: bool) {
    out.fill(rect, if hover { STEEL_LIGHT } else { STEEL });
    out.frame(rect, if on { CYAN } else { STEEL_DARK }, 2.0);
    out.text(
        rect.x + rect.w / 2.0,
        rect.y + (rect.h - TITLE_SIZE) / 2.0,
        glyph,
        TITLE_SIZE,
        if on { CYAN } else { TEXT },
        Align::Center,
    );
}

/// 竖向滚动条：`first` 与 `total` 以及 `visible` 都按行计。
pub fn scrollbar(out: &mut DrawList, track: Rect, first: usize, total: usize, visible: usize) {
    out.fill(track, WELL);
    out.frame(track, STEEL_LIGHT, 1.0);
    if total <= visible {
        return;
    }
    let frac = visible as f32 / total as f32;
    let h = (track.h * frac).max(14.0);
    let span = track.h - h;
    let at = span * first as f32 / (total - visible) as f32;
    let thumb = Rect::new(track.x + 1.0, track.y + at, track.w - 2.0, h);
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
}
