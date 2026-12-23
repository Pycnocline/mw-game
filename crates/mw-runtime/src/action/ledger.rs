//! 守恒账的数据类型：物品键、位置、非守恒来源与账本行。

use mw_coord::Coord;

/// 物品键：稳定名称加完整附加数据，不使用数值编号。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ResKey {
    /// 稳定的物品名称。
    pub item: String,
    /// 附加数据，按键升序。数据不同即不同的物品。
    pub data: Vec<(String, Vec<u8>)>,
}

impl ResKey {
    /// 构造物品键，并把附加数据按键升序归一。
    pub fn new(item: impl Into<String>, mut data: Vec<(String, Vec<u8>)>) -> Self {
        data.sort();
        Self {
            item: item.into(),
            data,
        }
    }

    /// 无附加数据的物品键。
    pub fn plain(item: impl Into<String>) -> Self {
        Self::new(item, Vec::new())
    }

    pub(crate) fn normalized(&self) -> Self {
        Self::new(self.item.clone(), self.data.clone())
    }
}

/// 非守恒来源或去向的原因。每种操作只允许白名单内的几种。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reason {
    /// 方块掉落。
    BlockDrop,
    /// 工具磨损。
    ToolWear,
    /// 消耗，例如放置方块扣料。
    Consume,
    /// 生成。
    Spawn,
}

/// 物品所在的位置。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Place {
    /// 玩家背包，参数为玩家编号。
    Inventory(u64),
    /// 方块容器，参数为方块坐标。
    Container([Coord; 3]),
    /// 工厂机器内部（输入、输出与油箱合并成一处），参数为机器方块坐标。
    Machine([Coord; 3]),
    /// 地面掉落，参数为掉落编号，新建用 0。
    Ground(u64),
    /// 铸造来源。行的增减必须不大于 0，记为凭空来源。
    Mint(Reason),
    /// 销毁去向。行的增减必须不小于 0，记为凭空去向。
    Burn(Reason),
}

/// 守恒账。每行是某物品在某处的增减。
///
/// 守恒的写法：物品凭空出现写成 `Mint` 行减少、目标位置行增加，
/// 物品消失写成源位置行减少、`Burn` 行增加，同一物品所有行合计为 0。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ledger(pub Vec<(ResKey, Place, i64)>);

impl Ledger {
    /// 追加一行。
    pub fn push(&mut self, key: ResKey, place: Place, delta: i64) {
        self.0.push((key, place, delta));
    }

    /// 并入另一张账，保留行序。
    pub fn append(&mut self, other: Ledger) {
        self.0.extend(other.0);
    }

    /// 合并多张账。
    pub fn merged(parts: impl IntoIterator<Item = Ledger>) -> Ledger {
        let mut all = Ledger::default();
        for part in parts {
            all.append(part);
        }
        all
    }
}
