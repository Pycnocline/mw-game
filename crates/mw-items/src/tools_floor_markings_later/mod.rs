//! 地面标线规则：喷涂罐、涂料、刮刀、粉笔、紫外涂料与贴花自动对齐。
//!
//! 贴花落在方块的某个面上（地面或四面墙），每个面有有限的贴花槽；
//! 喷涂每次耗 1 点涂料，刮刀清除贴花且不返还涂料；粉笔标记不占槽、不耗涂料，
//! 两分钟后褪去；紫外涂料只在紫外灯下可见。全部为整数运算，只依赖调用方传入的游戏时间（毫秒）。

mod canvas;
mod decal;

pub use canvas::Canvas;
pub use decal::{shape_for, Decal};
use mw_coord::Coord;

/// 方块坐标。
pub type Pos = (Coord, Coord, Coord);

/// 粉笔标记存留的游戏时间：两分钟。
pub const CHALK_LIFETIME_MS: u64 = 120_000;
/// 每次喷涂耗的涂料点数。
pub const PAINT_PER_SPRAY: u32 = 1;

/// 贴花所在的面。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Face {
    /// 方块顶面（地面）。
    Floor,
    /// 墙面，参数为朝向 0 至 3（北、东、南、西）。
    Wall(u8),
}

/// 涂料的八种颜色。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Color {
    /// 白。
    White,
    /// 黑。
    Black,
    /// 红。
    Red,
    /// 橙。
    Orange,
    /// 黄。
    Yellow,
    /// 绿。
    Green,
    /// 蓝。
    Blue,
    /// 紫。
    Purple,
}

impl Color {
    /// 全部颜色，与登记册顺序一致。
    pub const ALL: [Color; 8] = [
        Color::White,
        Color::Black,
        Color::Red,
        Color::Orange,
        Color::Yellow,
        Color::Green,
        Color::Blue,
        Color::Purple,
    ];

    /// 涂料物品标识，如 `base:paint_white`。
    pub fn paint_key(self) -> &'static str {
        const K: [&str; 8] = [
            "base:paint_white",
            "base:paint_black",
            "base:paint_red",
            "base:paint_orange",
            "base:paint_yellow",
            "base:paint_green",
            "base:paint_blue",
            "base:paint_purple",
        ];
        K[self as usize]
    }

    /// 由涂料物品标识反查颜色。
    pub fn from_paint_key(key: &str) -> Option<Color> {
        Self::ALL.into_iter().find(|c| c.paint_key() == key)
    }
}

/// 一处已画的贴花。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    /// 图案。
    pub decal: Decal,
    /// 涂料颜色。
    pub color: Color,
    /// 是否为紫外涂料（只在紫外灯下可见）。
    pub uv: bool,
    /// 旋转，四分之一圈的个数 0 至 3。
    pub rot: u8,
}

/// 喷涂失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SprayError {
    /// 罐里涂料不足。
    NoPaint,
    /// 该面贴花槽已满。
    SlotsFull,
}
