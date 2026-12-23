//! 生命、饱腹、氧气的像素图标。自绘的 9×9 点阵，一格是一个美术像素。
//!
//! 字符含义：`.` 透明，`k` 描边，`f` 主色，`h` 高光，`d` 暗面，`b` 骨头。
//! `f`、`h`、`d` 随数值填色，没有数值的部分画成暗底。

use egui::{Color32, Painter, Pos2, Rect};

/// 图标边长，美术像素。
pub(super) const CELLS: usize = 9;

pub(super) type Sprite = [&'static str; CELLS];

pub(super) const HEART: Sprite = [
    ".kk...kk.",
    "kffk.kffk",
    "kfhffkffk",
    "kfhfffffk",
    "kffffffdk",
    ".kfffffk.",
    "..kffdk..",
    "...kdk...",
    "....k....",
];

pub(super) const DRUMSTICK: Sprite = [
    ".kkkk....",
    "kffffk...",
    "kfhhffk..",
    "kfhfffk..",
    "kffffdk..",
    ".kffdkbk.",
    "..kkkkbk.",
    ".....kbbk",
    "......kk.",
];

pub(super) const BUBBLE: Sprite = [
    "..kkkkk..",
    ".kfffffk.",
    "kfhhffffk",
    "kfhfffffk",
    "kfffffffk",
    "kfffffffk",
    "kffffffdk",
    ".kfffddk.",
    "..kkkkk..",
];

pub(super) const ARMOR: Sprite = [
    ".kk...kk.",
    "kfhkkkffk",
    "kfhfffdfk",
    ".kffffdk.",
    ".kffffdk.",
    ".kffffdk.",
    ".kffffdk.",
    "..kffdk..",
    "...kkk...",
];

/// 填色区域。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Fill {
    Empty,
    Left,
    Right,
    Full,
}

impl Fill {
    fn covers(self, column: usize) -> bool {
        match self {
            Fill::Empty => false,
            Fill::Left => column <= CELLS / 2,
            Fill::Right => column >= CELLS / 2,
            Fill::Full => true,
        }
    }
}

/// 一个图标的三种色：主色、高光、暗面。
pub(super) type Tones = [Color32; 3];

const OUTLINE: Color32 = Color32::from_rgb(14, 12, 16);
const EMPTY: Color32 = Color32::from_rgb(52, 46, 54);
const BONE: Color32 = Color32::from_rgb(232, 224, 204);

/// 美术像素的边长（点）：取不超过 `units` 的整数个物理像素，至少一个。
pub(super) fn art_size(units: f32, pixels_per_point: f32) -> f32 {
    (units * pixels_per_point + 1e-3).floor().max(1.) / pixels_per_point
}

/// 把图标左上角对到整物理像素上画出来。同一行里同色的连续格子合成一个矩形，避免接缝。
pub(super) fn draw(p: &Painter, at: Pos2, art: f32, sprite: &Sprite, fill: Fill, tones: Tones) {
    let ppp = p.ctx().pixels_per_point();
    let snap = |v: f32| (v * ppp).round() / ppp;
    let at = Pos2::new(snap(at.x), snap(at.y));
    for (y, row) in sprite.iter().enumerate() {
        let color = |x: usize| {
            let c = row.as_bytes()[x];
            let tone = match c {
                b'k' => return Some(OUTLINE),
                b'b' if fill != Fill::Empty => return Some(BONE),
                b'f' => tones[0],
                b'h' => tones[1],
                b'd' => tones[2],
                b'b' => EMPTY,
                _ => return None,
            };
            Some(if fill.covers(x) { tone } else { EMPTY })
        };
        let mut x = 0;
        while x < CELLS {
            let here = color(x);
            let mut end = x + 1;
            while end < CELLS && color(end) == here {
                end += 1;
            }
            if let Some(c) = here {
                let min = at + egui::vec2(x as f32, y as f32) * art;
                let size = egui::vec2((end - x) as f32, 1.) * art;
                p.rect_filled(Rect::from_min_size(min, size), 0., c);
            }
            x = end;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprites_are_square_and_use_known_marks() {
        for sprite in [HEART, DRUMSTICK, BUBBLE, ARMOR] {
            for row in sprite {
                assert_eq!(row.len(), CELLS, "{row}");
                assert!(row.bytes().all(|c| b".kfhdb".contains(&c)), "{row}");
            }
        }
    }

    #[test]
    fn art_pixels_are_whole_physical_pixels() {
        for (units, ppp) in [(2., 1.), (2., 1.25), (4., 1.5), (1., 0.75)] {
            let physical = art_size(units, ppp) * ppp;
            assert!((physical - physical.round()).abs() < 1e-4 && physical >= 1.);
            assert!(art_size(units, ppp) <= units.max(1. / ppp) + 1e-4);
        }
    }
}
