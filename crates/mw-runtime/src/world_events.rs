//! 底座统一的世界变更事件。宿主（世界与区块的拥有者）在提交变更后调用
//! [crate::World::publish]，所有订阅系统在下一次运行时通过 `ctx.events::<T>()` 读到同一批值。
//! 方块以运行期句柄（注册表 `block` 类名称表）表示，跨存档仍以名称为准。
use crate::{BlockPos, ChunkPos};

/// 方块放置已提交。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockPlaced {
    /// 位置。
    pub pos: BlockPos,
    /// 放置后的方块句柄。
    pub block: u32,
}

/// 方块拆除已提交。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockRemoved {
    /// 位置。
    pub pos: BlockPos,
    /// 被拆除的方块句柄。
    pub block: u32,
}

/// 区块已加载并可被模拟读取。与真实方块变更分开。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkLoaded {
    /// 区块坐标。
    pub pos: ChunkPos,
}

/// 区块已卸载，订阅者应释放对应缓存。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkUnloaded {
    /// 区块坐标。
    pub pos: ChunkPos,
}
