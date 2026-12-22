//! 站点页的盘面格子：页面开头的若干按钮排成居中的正方形。

use crate::draw::Rect;

/// 一格的边长。
pub(crate) const CELL: f32 = 26.0;
const GAP: f32 = 2.0;

/// `cells` 格排成正方形时每行的格数。
pub(crate) fn columns(cells: usize) -> usize {
    (1..).find(|c| c * c >= cells).unwrap_or(1)
}

/// 盘面占的高度；没有格子时为零。
pub(crate) fn height(cells: usize) -> f32 {
    if cells == 0 {
        return 0.0;
    }
    cells.div_ceil(columns(cells)) as f32 * (CELL + GAP)
}

/// 第 `i` 格的矩形：`(left, top)` 是内容区左上角，`width` 是内容区宽。
pub(crate) fn rect(i: usize, cells: usize, left: f32, top: f32, width: f32) -> Rect {
    let cols = columns(cells);
    let span = cols as f32 * (CELL + GAP) - GAP;
    Rect::new(
        left + ((width - span) / 2.0).floor() + (i % cols) as f32 * (CELL + GAP),
        top + (i / cols) as f32 * (CELL + GAP),
        CELL,
        CELL,
    )
}
