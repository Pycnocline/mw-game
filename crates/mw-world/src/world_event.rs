//! 世界发出的变更事件。定义从 `world` 模块搬出，`world` 重新导出，公开路径不变。

use crate::block::BlockId;
use crate::coords::{BlockPos, ChunkPos};

/// 世界发出的事件，按发生顺序由 [`crate::World::drain_events`] 取走。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldEvent {
    /// 一格方块从 `old` 变成了 `new`。
    BlockChanged {
        /// 方块坐标。
        pos: BlockPos,
        /// 改前的方块编号。
        old: BlockId,
        /// 改后的方块编号。
        new: BlockId,
    },
    /// 区块已加载进世界。
    ChunkLoaded(ChunkPos),
    /// 区块已移出世界。
    ChunkUnloaded(ChunkPos),
}
