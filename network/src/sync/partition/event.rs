//! 分区事件与发布操作。

use mw_wire::WireActorDelta;
use mw_world::ChunkPos;

/// 一次发布中的单个操作，由宿主在世界推进后提交。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// 在区块里创建一次驻留；驻留号取本次发布的序号。`delta` 须是 `Spawned`。
    Spawn {
        /// 目标区块。
        chunk: ChunkPos,
        /// 完整出生记录。
        delta: WireActorDelta,
    },
    /// 驻留内的位姿变化。`delta` 须是 `Moved`。
    Move {
        /// 驻留所在区块。
        chunk: ChunkPos,
        /// 驻留号，来自创建它的 `Spawn`。
        res: u64,
        /// 新位姿。
        delta: WireActorDelta,
    },
    /// 结束一次驻留。
    Remove {
        /// 驻留所在区块。
        chunk: ChunkPos,
        /// 驻留号。
        res: u64,
        /// 生物编号。
        id: u64,
    },
}

/// 已发布的事件：带发布序号和驻留号的增量。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    /// 所属区块。
    pub chunk: ChunkPos,
    /// 全服单调的发布序号；同一次发布的事件相同。
    pub seq: u64,
    /// 驻留号。`Spawned` 等于自己的 `seq`。
    pub res: u64,
    /// 线缆增量。
    pub delta: WireActorDelta,
}

/// 线缆增量对应的生物编号。
pub(super) fn delta_id(delta: &WireActorDelta) -> u64 {
    match *delta {
        WireActorDelta::Spawned { id, .. }
        | WireActorDelta::Moved { id, .. }
        | WireActorDelta::Removed { id } => id,
    }
}

impl Event {
    /// 事件对应的生物编号。
    pub fn id(&self) -> u64 {
        delta_id(&self.delta)
    }
}
