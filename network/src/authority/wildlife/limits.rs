//! 固定版本快照预算与分区历史预算独立。
use crate::sync::{PartHistoryConfig, PartStoreConfig};

/// 独立服务端的分区生物缓存限额。
#[derive(Clone, Copy, Debug, Default)]
pub struct WildlifeLimits {
    /// 各区块历史帧与全服历史字节上限。
    pub history: PartHistoryConfig,
    /// 每玩家、全服未完成快照的累计字节上限和保留时长。
    pub snapshots: PartStoreConfig,
}
