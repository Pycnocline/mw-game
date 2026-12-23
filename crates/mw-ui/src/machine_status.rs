//! 机器窗口顶部的状态条：色块加一句话，说明在做什么或为什么停。

use crate::draw::{Align, Color, DrawList, Rect};
use crate::theme::*;
use crate::widgets::{text_width, tooltip};

/// 状态条高度，连同它下面的间距。
pub(crate) const BAR_SPACE: f32 = 26.0;

/// 状态的性质，决定色块颜色。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    /// 在生产。
    Running,
    /// 等玩家放料或选配方。
    Waiting,
    /// 出了问题：没电、堵了、档位不够。
    Blocked,
    /// 停机或没有可说的。
    #[default]
    Quiet,
}

/// 复用共享字符宽度估算函数按可用宽度截断文字。
fn clipped(text: &str, width: f32) -> (String, bool) {
    let mut used = 0.0;
    for (at, c) in text.char_indices() {
        let mut buf = [0u8; 4];
        used += text_width(c.encode_utf8(&mut buf));
        if used > width - TEXT_SIZE {
            return (format!("{}…", &text[..at]), true);
        }
    }
    (text.to_owned(), false)
}

/// 色块颜色；安静的状态不画色块（状态条上用次要文字色）。
pub(crate) fn color(tone: Tone) -> Option<Color> {
    match tone {
        Tone::Running => Some(GOOD),
        Tone::Waiting => Some(ENERGY),
        Tone::Blocked => Some(WARN),
        Tone::Quiet => None,
    }
}

pub(crate) fn draw(
    out: &mut DrawList,
    bar: Rect,
    tone: Tone,
    text: &str,
    pointer: (f32, f32),
    screen: (f32, f32),
) {
    let mark = color(tone).unwrap_or(TEXT_DIM);
    out.fill(Rect::new(bar.x, bar.y, 5.0, bar.h), mark);
    let (short, cut) = clipped(text, bar.w - 10.0);
    out.text(
        bar.x + 10.0,
        bar.y + (bar.h - TEXT_SIZE) / 2.0,
        short,
        TEXT_SIZE,
        TEXT,
        Align::Left,
    );
    if cut && bar.contains(pointer.0, pointer.1) {
        tooltip(out, text, pointer.0, pointer.1, screen);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_reasons_are_cut_and_short_ones_kept() {
        assert_eq!(clipped("运转中", 300.0), ("运转中".to_owned(), false));
        let (short, cut) = clipped(&"缺料".repeat(40), 200.0);
        assert!(cut && short.ends_with('…') && short.chars().count() < 20);
    }
}
