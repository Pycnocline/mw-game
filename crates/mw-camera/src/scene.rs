//! 一次采样到的画面内容。坐标是世界坐标；视野外和看不到的项由本包丢掉。

use mw_coord::Coord;

/// 机器状态码，网页按它上色。
pub mod status {
    /// 没有订单，空闲。
    pub const IDLE: u8 = 0;
    /// 正在生产。
    pub const RUNNING: u8 = 1;
    /// 缺料。
    pub const MISSING: u8 = 2;
    /// 缺电。
    pub const NO_POWER: u8 = 3;
    /// 其他原因停着（产物堵住、缺流体等）。
    pub const BLOCKED: u8 = 4;
}

/// 一台机器。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Machine {
    /// 所在格。
    pub pos: [Coord; 3],
    /// 状态码，见 [`status`]。
    pub status: u8,
    /// 当前批次进度，千分比。
    pub progress: u16,
    /// 缺料时还差的数量。
    pub shortfall: u32,
}

/// 一批在途货物。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cargo {
    /// 所在格。
    pub pos: [Coord; 3],
    /// 物品编号。
    pub item: u16,
    /// 数量。
    pub count: u32,
}

/// 实体种类。玩家只有匿名轮廓，类型上就带不出名字、装备和背包。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActorKind {
    /// 玩家。
    Player,
    /// 生物，带种类编号。
    Creature(u16),
}

/// 一个实体。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Actor {
    /// 脚下位置，单位是 1/32 格。
    pub pos: [Coord; 3],
    /// 种类。
    pub kind: ActorKind,
}

/// 方块之外的标记清单。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scene {
    /// 机器。
    pub machines: Vec<Machine>,
    /// 在途货物。
    pub cargo: Vec<Cargo>,
    /// 实体。
    pub actors: Vec<Actor>,
}
