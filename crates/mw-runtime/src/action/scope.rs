//! 作用域修订：域名加域内键，以及读到的预期修订。

use mw_coord::Coord;

/// 域内的修订粒度。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum ScopeKey {
    /// 整个域，对应 `World::revision(系统名)`。
    Whole,
    /// 区块坐标。
    Chunk([Coord; 3]),
    /// 方块坐标。
    Block([Coord; 3]),
    /// 玩家编号。
    Player(u64),
    /// 实体或掉落编号。
    Entity(u64),
}

/// 修订作用域：域名与域内键。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Scope {
    /// 域名，等于 `System::name`。
    pub domain: &'static str,
    /// 域内键。
    pub key: ScopeKey,
}

impl Scope {
    /// 整个域的作用域。
    pub const fn whole(domain: &'static str) -> Self {
        Self {
            domain,
            key: ScopeKey::Whole,
        }
    }
}

/// 预期修订：核对时读到的值，提交时必须仍相等。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pin {
    /// 被读取的作用域。
    pub scope: Scope,
    /// 读到的修订号。
    pub rev: u64,
}
