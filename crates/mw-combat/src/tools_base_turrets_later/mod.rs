//! 基地炮台后期内容组规则：三级守卫塔、改装件、供电扩展、目标名单、射程投影、
//! 地面陷阱、路障与护墙、警报器。纯整数逻辑，只依赖调用方给出的游戏时间（毫秒）。
//! 世界状态（生物位置、分类、伤害结算）由调用方提供。

mod rig;
mod traps;

use mw_coord::Coord;
pub use rig::*;
pub use traps::*;

/// 生物类别。玩家与中立生物永远不是攻击或触发对象。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// 玩家。
    Player,
    /// 中立生物。
    Neutral,
    /// 地表敌对生物。
    Surface,
    /// 洞穴敌对生物。
    Cave,
    /// 精英敌对生物。
    Elite,
}

impl Kind {
    /// 是否为敌对类别（地表、洞穴、精英）。
    pub fn is_hostile(self) -> bool {
        matches!(self, Self::Surface | Self::Cave | Self::Elite)
    }
}

/// 炮台、陷阱与警报器看到的一个生物快照。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Creature {
    /// 生物编号。
    pub id: u64,
    /// 格坐标。
    pub pos: [Coord; 3],
    /// 生物类别。
    pub kind: Kind,
}
