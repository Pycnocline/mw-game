//! 只读视图：核对读到的全部工厂状态，由宿主实现。

use crate::Kind;
use mw_runtime::Coord;

/// 工厂域的只读视图。
pub trait FactoryRead {
    /// 是否当前物品表配套的同频箱方块。
    fn frequency_chest(&self, _id: u32) -> bool {
        false
    }

    /// 预检同频窗口操作，成功返回操作后的电荷（实体箱为 0）。
    fn frequency(&self, _visit: crate::frequency::Visit<'_>) -> Option<u8> {
        None
    }

    /// 整个工厂域的修订。
    fn rev(&self) -> u64;

    /// 该坐标上的机器还能接受多少件 `item`（按 `kind`：输入口、油箱、输出口库存）。
    /// 没有这种机器、物品不被接受（配方不吃它、不是燃料）时为 `None`；
    /// [`Kind::Take`] 时返回输出口里现有的件数，[`Kind::Withdraw`] 时返回输入口里现有的件数。
    fn room(&self, kind: Kind, pos: [Coord; 3], item: &str) -> Option<u32>;

    /// 该坐标上的机器是否做得了配方 `recipe`；`None`（自动）只要那里有机器就行。
    /// 默认都不行，只有支持选配方的宿主覆盖它。
    fn offers(&self, _pos: [Coord; 3], _recipe: Option<u32>) -> bool {
        false
    }

    /// 该坐标上的方块是否登记了“使用”行为（[`Kind::Use`]）。默认都没有。
    fn usable(&self, _pos: [Coord; 3]) -> bool {
        false
    }

    /// 目标是否是请求桌，或已安装请求台模块的节点。绑定时只看这一格。
    fn route_desk(&self, _pos: [Coord; 3]) -> bool {
        false
    }

    /// 在调度节点上写盘。没有源程序时取节点的当前配置，有源程序时校验并复制。
    /// 不是节点、模块不合规或物品未登记时返回 `None`。
    fn disk_program(&self, _pos: [Coord; 3], _source: Option<&[u8]>) -> Option<Vec<u8>> {
        None
    }

    /// 该坐标上机器本来的方块编号（运转外观按本体认）；不是机器为 `None`。
    fn machine_block(&self, _pos: [Coord; 3]) -> Option<u32> {
        None
    }

    /// 该坐标上现在能取进背包的个体：物品名与附加数据。`female` 为 `None` 时不分性别。
    fn specimen(&self, _pos: [Coord; 3], _female: Option<bool>) -> Option<(String, Vec<u8>)> {
        None
    }

    /// 该坐标上的管件能否接受设置 `spec`（[`Kind::Configure`] 的物品名）。默认都不能。
    fn configurable(&self, _pos: [Coord; 3], _spec: &str) -> bool {
        false
    }

    /// 该坐标某面上当前贴着的面件物品键（不含 `base:` 前缀）；没有或不支持时为 `None`。
    fn cover_at(&self, _pos: [Coord; 3], _face: u8) -> Option<String> {
        None
    }
}
