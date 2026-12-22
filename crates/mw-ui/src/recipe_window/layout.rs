//! 配方窗口各部分的位置。绘制和点击用同一份，不会错位。

use super::{Card, Cell, Page};
use crate::draw::Rect;

pub(crate) const SLOT: f32 = 30.0;
const WIDTH: f32 = 272.0;
const TAB: f32 = 30.0;
/// 页签行、标题行、页码行加内边距。
const HEAD: f32 = 58.0;
const CARD: f32 = 110.0;
const GAP: f32 = 6.0;
const HEIGHT: f32 = HEAD + 2.0 * CARD + 2.0 * GAP + 4.0;

pub(crate) struct CardPlace {
    pub rect: Rect,
    pub cells: Vec<(Rect, Cell)>,
    pub arrow: Rect,
    /// “摆进合成格”的位置，在卡片右下角。
    pub plus: Rect,
}

pub(crate) struct Layout {
    pub body: Rect,
    /// 页签序号与位置；放不下时只排当前页签所在的那一组，其余用标题箭头翻到。
    pub tabs: Vec<(usize, Rect)>,
    /// 返回上一步的按钮。
    pub back: Rect,
    pub close: Rect,
    /// 标题行和页码行的左右箭头。
    pub title: (Rect, Rect),
    pub pager: (Rect, Rect),
    pub cards: Vec<CardPlace>,
    /// 打开生产流程图的按钮，挂在窗口下沿；查全部流体时没有。
    pub flow: Rect,
}

impl Layout {
    /// 窗口连同页签占的范围。
    pub(crate) fn bounds(&self) -> Rect {
        let b = self.body;
        Rect::new(b.x, b.y - TAB, b.w, b.h + TAB)
    }
}

/// `area` 是查询栏左边的空当，窗口放在它中间。
pub(crate) fn layout(area: Rect, page: &Page) -> Layout {
    let w = WIDTH.min(area.w);
    let x = (area.x + (area.w - w) / 2.0).floor();
    let y = (area.y + ((area.h - HEIGHT - TAB) / 2.0).max(0.0) + TAB).floor();
    let body = Rect::new(x, y, w, HEIGHT);
    let tab_w = TAB - 2.0;
    let fit = (((w - 8.0 - 2.0 * (TAB + 2.0)) / tab_w) as usize).max(1);
    let first = page.category / fit * fit;
    let tabs = (first..page.categories.len().min(first + fit))
        .map(|i| {
            let left = x + 4.0 + (i - first) as f32 * tab_w;
            (i, Rect::new(left, y - TAB + 2.0, tab_w - 2.0, TAB))
        })
        .collect();
    let small = |x: f32, y: f32| Rect::new(x, y, 20.0, 18.0);
    let row = |y: f32| (small(x + 8.0, y), small(x + w - 28.0, y));
    let cards = page
        .cards
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let top = y + HEAD + i as f32 * (CARD + GAP);
            place_card(Rect::new(x + 10.0, top, w - 20.0, CARD), c)
        })
        .collect();
    Layout {
        body,
        tabs,
        back: Rect::new(x + w - 2.0 * (TAB - 2.0) - 4.0, y - TAB + 6.0, 24.0, 22.0),
        close: Rect::new(x + w - TAB + 2.0, y - TAB + 6.0, 24.0, 22.0),
        title: row(y + 8.0),
        pager: row(y + 30.0),
        cards,
        flow: Rect::new(
            (x + (w - 130.0) / 2.0).floor(),
            body.bottom() + 2.0,
            130.0,
            22.0,
        ),
    }
}

fn place_card(rect: Rect, c: &Card) -> CardPlace {
    let (x, y) = (rect.x + 8.0, rect.y + 7.0);
    let grid = c.process.is_none();
    let at = |col: usize, row: usize, x: f32, y: f32| {
        Rect::new(x + col as f32 * SLOT, y + row as f32 * SLOT, SLOT, SLOT)
    };
    let mut cells = Vec::new();
    // 投入：合成固定 3×3；加工最多三列，居中偏上。
    let cols = 3;
    let rows = if grid {
        3
    } else {
        c.inputs.len().div_ceil(cols).clamp(1, 2)
    };
    let top = if grid { y } else { y + 4.0 };
    for (i, cell) in c.inputs.iter().enumerate().take(cols * rows) {
        cells.push((at(i % cols, i / cols, x, top), cell.clone()));
    }
    let mid = if grid {
        y + SLOT
    } else {
        top + (rows - 1) as f32 * SLOT / 2.0
    };
    let arrow = Rect::new(x + 3.0 * SLOT + 8.0, mid + 4.0, 34.0, SLOT - 8.0);
    let out_x = arrow.right() + 10.0;
    for (i, cell) in c.outputs.iter().enumerate().take(4) {
        let slot = if c.outputs.len() == 1 {
            Rect::new(out_x, mid - 4.0, SLOT + 8.0, SLOT + 8.0)
        } else {
            at(i % 2, i / 2, out_x, mid)
        };
        cells.push((slot, cell.clone()));
    }
    CardPlace {
        rect,
        cells,
        arrow,
        plus: Rect::new(rect.right() - 24.0, rect.bottom() - 24.0, 18.0, 18.0),
    }
}
