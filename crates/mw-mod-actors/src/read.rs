//! 只读视图特征，`Domain::View` 即 `dyn ActorsRead`。

use crate::ActorsState;
use mw_runtime::{ActorBook, ActorSpec, Handle, NameTable};
use std::collections::BTreeMap;

/// 生物域的只读视图。服务端由快照适配，单机直接借用 [`ActorsState`]。
pub trait ActorsRead {
    /// 实体台账（活跃、停放桶、移动余数）。
    fn book(&self) -> &ActorBook;
    /// 上次推进到的游戏毫秒。
    fn clock_ms(&self) -> u64;
    /// 种类名称表，槽位即存档中的种类编号。
    fn names(&self) -> &NameTable;
    /// 各种类的规格。
    fn specs(&self) -> &BTreeMap<Handle, ActorSpec>;
    /// 被动游走的世界种子。
    fn seed(&self) -> u64;
    /// 整个域的修订。
    fn rev(&self) -> u64;
    /// 单个实体的修订，未被写过为 0。
    fn entity_rev(&self, id: u64) -> u64;
}

impl ActorsRead for ActorsState {
    fn book(&self) -> &ActorBook {
        &self.book
    }
    fn clock_ms(&self) -> u64 {
        self.clock_ms
    }
    fn names(&self) -> &NameTable {
        &self.names
    }
    fn specs(&self) -> &BTreeMap<Handle, ActorSpec> {
        &self.specs
    }
    fn seed(&self) -> u64 {
        self.seed
    }
    fn rev(&self) -> u64 {
        self.rev
    }
    fn entity_rev(&self, id: u64) -> u64 {
        self.entity_revs.get(&id).copied().unwrap_or(0)
    }
}
