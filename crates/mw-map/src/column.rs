//! 地图上的一列：最高的实心面或水底。

use mw_coord::Coord;

/// 一列地表的摘要。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Column {
    /// 表面的高度（方块格坐标）。水下为水底的高度。
    pub height: i32,
    /// 地表方块的 RGB 颜色。
    pub color: [u8; 3],
    /// 表面上方水的深度，0 表示没有水。
    pub water: u8,
}

/// 世界的只读来源。
pub trait MapSource {
    /// `(x, z)` 这一列的地表，所在区块没加载时返回 `None`。`near_y` 是玩家的高度，
    /// 实现用它决定从多高往下找，免得每列都从世界顶端开始。
    fn column(&self, x: Coord, z: Coord, near_y: i32) -> Option<Column>;
}
