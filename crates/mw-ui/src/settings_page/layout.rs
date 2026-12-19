//! 设置页的窗口几何计算。

use super::*;

/// 当前窗口大小下的几何。
pub(super) struct Geometry {
    pub(super) panel: Rect,
    pub(super) tabs: Vec<Rect>,
    pub(super) viewport: Rect,
    pub(super) cols: usize,
    pub(super) cell_w: f32,
    pub(super) visible_rows: usize,
    pub(super) done: Rect,
}

pub(super) fn geometry(size: (f32, f32), rows_needed: usize) -> Geometry {
    let width = SETTINGS_WIDTH.min((size.0 - 8.0).max(120.0));
    let inner = width - 2.0 * PAD - BAR_W - 4.0;
    let cols = if inner >= 2.0 * MIN_COL + GAP { 2 } else { 1 };
    let cell_w = (inner - GAP * (cols as f32 - 1.0)) / cols as f32;
    let fixed = HEAD_H + TABS_H + 6.0 + FOOT_H + PAD;
    let fit = (((size.1 - 8.0 - fixed) / CELL_H).floor() as usize).max(1);
    let visible_rows = fit.min(rows_needed.max(1));
    let h = fixed + visible_rows as f32 * CELL_H;
    let panel = Rect::new(
        ((size.0 - width) / 2.0).floor(),
        ((size.1 - h) / 2.0).floor().max(0.0),
        width,
        h,
    );
    let tab_w = (width - 2.0 * PAD) / TABS.len() as f32;
    let tabs = (0..TABS.len())
        .map(|i| {
            Rect::new(
                panel.x + PAD + i as f32 * tab_w,
                panel.y + HEAD_H,
                tab_w - 4.0,
                TABS_H,
            )
        })
        .collect();
    let viewport = Rect::new(
        panel.x + PAD,
        panel.y + HEAD_H + TABS_H + 6.0,
        inner,
        visible_rows as f32 * CELL_H,
    );
    let done = Rect::new(
        panel.x + PAD,
        panel.bottom() - FOOT_H - PAD / 2.0,
        width - 2.0 * PAD,
        FOOT_H - 4.0,
    );
    Geometry {
        panel,
        tabs,
        viewport,
        cols,
        cell_w,
        visible_rows,
        done,
    }
}

/// 一页最多需要几行（取各页最大值，所以换页时面板高度不跳）。
pub(super) fn max_rows(cols: usize) -> usize {
    TABS.iter()
        .map(|t| t.1.len().div_ceil(cols))
        .max()
        .unwrap_or(1)
}
