//! 站点页里的分层俯视图：多方块结构哪格放对了、哪格还缺。

use crate::draw::{Align, DrawList, Rect};
use crate::machine::Tone;
use crate::theme::*;

const CELL: f32 = 12.0;
const LAYER_GAP: f32 = 12.0;
const LABEL_H: f32 = TEXT_SIZE + 4.0;

/// 格子状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Present,
    Missing,
    /// 放了别的方块，要先拆掉。
    Wrong,
    Controller,
}

/// 一层：`cells` 是 `(列, 行, 状态)`，没列出的格子不属于结构。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layer {
    pub label: String,
    pub width: u32,
    pub depth: u32,
    pub cells: Vec<(u32, u32, Mark)>,
}

fn size(layer: &Layer) -> (f32, f32) {
    // 窄层也要放得下层号。
    let w = (layer.width as f32 * CELL).max(4.0 * TEXT_SIZE);
    (w, LABEL_H + layer.depth as f32 * CELL)
}

/// 从左到右摆开，放不下换行；返回每层左上角与总高。
fn place(layers: &[Layer], width: f32) -> (Vec<(f32, f32)>, f32) {
    let (mut x, mut y, mut row_h) = (0.0, 0.0, 0.0f32);
    let mut at = Vec::with_capacity(layers.len());
    for layer in layers {
        let (w, h) = size(layer);
        if x > 0.0 && x + w > width {
            (x, y, row_h) = (0.0, y + row_h + LAYER_GAP, 0.0);
        }
        at.push((x, y));
        x += w + LAYER_GAP;
        row_h = row_h.max(h);
    }
    (at, y + row_h)
}

/// 画在给定宽度里要占多高；没有层为 0。
pub(crate) fn height(layers: &[Layer], width: f32) -> f32 {
    place(layers, width).1
}

pub(crate) fn draw(out: &mut DrawList, layers: &[Layer], origin: (f32, f32), width: f32) {
    let (at, _) = place(layers, width);
    for (layer, (dx, dy)) in layers.iter().zip(at) {
        let (x, y) = (origin.0 + dx, origin.1 + dy);
        out.text(x, y, &layer.label, TEXT_SIZE, TEXT, Align::Left);
        for &(col, row, mark) in &layer.cells {
            let tone = match mark {
                Mark::Present => Tone::Running,
                Mark::Missing => Tone::Blocked,
                Mark::Wrong => Tone::Waiting,
                Mark::Controller => Tone::Quiet,
            };
            let color = crate::machine_status::color(tone).unwrap_or(TEXT);
            let cell = Rect::new(
                x + col as f32 * CELL,
                y + LABEL_H + row as f32 * CELL,
                CELL - 2.0,
                CELL - 2.0,
            );
            out.fill(cell, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(width: u32) -> Layer {
        Layer {
            label: "1".into(),
            width,
            depth: 3,
            cells: vec![(0, 0, Mark::Missing)],
        }
    }

    #[test]
    fn layers_wrap_when_the_row_is_full() {
        let one = height(&[layer(10)], 300.0);
        assert_eq!(height(&[layer(10), layer(10)], 300.0), one);
        assert!(height(&[layer(10), layer(10), layer(10)], 300.0) > 2.0 * one);
        assert_eq!(height(&[], 300.0), 0.0);
    }
}
