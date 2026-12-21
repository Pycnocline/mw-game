//! 掉落物系统对外的事件与只读快照类型。

/// 单次玩家靠近拾取掉落物后向同刻后续阶段发出的事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DropCollected {
    /// 拾取到的物品编号。
    pub item: u32,
    /// 实际拾取的数量。
    pub count: u32,
}

/// 单个世界掉落物的只读视图。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DropView {
    /// 掉落物稳定编号。
    pub id: u64,
    /// 当前位置，单位米。
    pub pos: [f32; 3],
    /// 当前速度，单位米每秒。
    pub vel: [f32; 3],
    /// 物品编号。
    pub item: u32,
    /// 原存档中的数据号（0 表示无数据）。没有原始数据表的宿主不能将它当作普通物品拾取。
    pub data: u32,
    /// 堆叠数量。
    pub count: u32,
    /// 已存在时长，单位秒。
    pub age: f32,
    /// 剩余拾取冷却时间，单位秒。
    pub delay: f32,
}

/// 世界掉落物系统可跨线程读取的只读快照。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropsSnapshot {
    /// 当前推进到的游戏毫秒。
    pub now_ms: u64,
    /// 当前世界中的掉落物堆数量。
    pub drop_count: usize,
    /// 自开局或读档以来累计生成的物品总件数。
    pub total_spawned: u64,
    /// 自开局或读档以来累计被拾取的物品总件数。
    pub total_picked: u64,
    /// 当前全部掉落物视图，按编号升序排列。
    pub drops: Vec<DropView>,
}
