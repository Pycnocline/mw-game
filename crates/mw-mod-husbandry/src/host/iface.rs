//! 牧场对宿主的唯一依赖：世界坐标与生物位置属于外部输入，由宿主经此接口提供。

use mw_runtime::Coord;

/// 饲槽的方块坐标。
pub type PenPos = [Coord; 3];

/// 尚未归属任何畜栏的生物。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stray {
    /// 生物编号，由宿主分配。
    pub id: u64,
    /// 物种稳定名称，如 `base:animal_dairy`。
    pub species: String,
    /// 位置，毫米。
    pub pos_mm: [Coord; 3],
}

/// 牧场关心的方块类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    /// 草地方块，野生牲畜站在上面。
    Grass,
    /// 空气。
    Open,
    /// 其他方块。
    Other,
}

/// 宿主向牧场提供的只读视图与副作用。模块不读取世界、不直接生成生物。
pub trait PastureHost {
    /// 饲槽所在区块是否已加载。未加载的畜栏不绑定生物，也不推进。
    fn loaded(&self, pos: PenPos) -> bool;
    /// 世界种子，决定野生牲畜群的位置。
    fn seed(&self) -> u64;
    /// `pos` 处的方块类别；区块未装载返回 `None`。
    fn cell(&self, pos: PenPos) -> Option<Cell>;
    /// 当前活动的、未被牧场之外归属的生物。已绑定的编号由牧场自行排除。
    fn strays(&self) -> Vec<Stray>;
    /// 生成一只新生物，成功返回编号。
    fn spawn(&mut self, species: &str, pos_mm: [Coord; 3]) -> Option<u64>;
    /// 在 `at` 处掉落物品。
    fn drop_item(&mut self, at: PenPos, item: &str, n: u32);
    /// 是否立即把产出掉落到饲槽上方。否则暂存在畜栏，等玩家取走。
    fn auto_collect(&self) -> bool;
}
