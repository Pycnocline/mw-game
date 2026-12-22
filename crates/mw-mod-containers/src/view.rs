//! 只读视图：域核对读到的全部状态。

use crate::{Chest, Containers};

/// 容器域的只读视图，由宿主实现。不含地形，容器是否存在以这里为准。
pub trait ContainersRead {
    /// 手动弃置记录，不属于可自动搬运的箱格。
    fn disposal(&self, _pos: [i32; 3]) -> Option<&crate::disposal::Disposal> {
        None
    }
    /// 放置者与锁；没有记录时按未上锁处理。
    fn access(&self, pos: [i32; 3]) -> Option<&crate::Access>;
    /// 该坐标的容器，没有则为 `None`。
    fn chest(&self, pos: [i32; 3]) -> Option<&Chest>;
    /// 该坐标的修订号。容器被清空移除后修订仍保留，同一坐标重建不会撞上旧预期。
    fn rev(&self, pos: [i32; 3]) -> u64;
    /// 换算抽屉的物品对；宿主没装时换算抽屉按普通抽屉处理。
    fn pairs(&self) -> Option<&crate::Pairs> {
        None
    }
    /// 物品的单格堆叠上限，物品名未登记返回 `None`。键里的附加数据不影响上限。
    fn max_stack(&self, item: &str) -> Option<u32>;
}

impl ContainersRead for Containers {
    fn disposal(&self, pos: [i32; 3]) -> Option<&crate::disposal::Disposal> {
        self.disposals.get(pos)
    }
    fn access(&self, pos: [i32; 3]) -> Option<&crate::Access> {
        self.locks.get(pos).map(AsRef::as_ref)
    }
    fn chest(&self, pos: [i32; 3]) -> Option<&Chest> {
        self.get(pos)
    }
    fn rev(&self, pos: [i32; 3]) -> u64 {
        self.revision(pos)
    }
    fn pairs(&self) -> Option<&crate::Pairs> {
        Some(Containers::pairs(self))
    }
    fn max_stack(&self, item: &str) -> Option<u32> {
        let id = self.items().id(item)?;
        Some(self.items().max_stack(id))
    }
}
