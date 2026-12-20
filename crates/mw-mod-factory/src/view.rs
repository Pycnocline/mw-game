//! 只读视图：核对读到的全部工厂状态，由宿主实现。

use crate::Kind;

/// 工厂域的只读视图。
pub trait FactoryRead {
    /// 整个工厂域的修订。
    fn rev(&self) -> u64;

    /// 该坐标上的机器还能接受多少件 `item`（按 `kind`：输入口、油箱、输出口库存）。
    /// 没有这种机器、物品不被接受（配方不吃它、不是燃料）时为 `None`；
    /// [`Kind::Take`] 时返回输出口里现有的件数。
    fn room(&self, kind: Kind, pos: [i32; 3], item: &str) -> Option<u32>;
}
