//! 快照暂存的公开类型：配置、句柄、版本、分页结果与指标。

use super::mirror::Tracked;

/// 暂存配置，均可由服务端设置。
#[derive(Clone, Copy, Debug)]
pub struct StoreConfig {
    /// 单个玩家暂存的字节上限。
    pub per_player_bytes: usize,
    /// 全服暂存的字节上限。
    pub total_bytes: usize,
    /// 快照保留期限（毫秒，由调用方的时钟给出）。
    pub ttl_ms: u64,
    /// 末页发出后额外保留多久（毫秒），让丢了末页回复的客户端能重试同一页。
    pub done_grace_ms: u64,
}
impl Default for StoreConfig {
    fn default() -> Self {
        Self {
            per_player_bytes: 16 << 20,
            total_bytes: 64 << 20,
            ttl_ms: 30_000,
            done_grace_ms: 5_000,
        }
    }
}

/// 快照句柄，即续传游标里的快照版本部分。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SnapshotId(pub u64);

/// 快照对应的流版本：此后的增量从 `rev` 之后接。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Version {
    /// 区块流代次。
    pub stream_epoch: u64,
    /// 区块修订号。
    pub rev: u64,
}

/// 拒绝暂存新快照的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refuse {
    /// 玩家或全服暂存预算不足。
    Budget,
}

/// 分页结果。
#[derive(Debug, PartialEq)]
pub enum PageResult {
    /// 一页实体；`next` 为下一页偏移，`None` 表示已是最后一页。
    Page {
        /// 本页（生物编号，记录），按编号排序。
        entities: Vec<(u64, Tracked)>,
        /// 下一页偏移。
        next: Option<usize>,
        /// 快照版本。
        version: Version,
    },
    /// 快照已过期、被回收、流代次失效或不存在：客户端丢弃暂存，重新开始。
    Restart,
    /// 订阅代次与快照不符，快照一并作废。
    NoAccess,
}

/// 运行指标。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StoreStats {
    /// 当前暂存字节。
    pub bytes: usize,
    /// 当前暂存的快照数。
    pub staged: usize,
    /// 因预算被拒绝的快照数。
    pub refused: u64,
    /// 返回 `Restart` 的次数。
    pub restarts: u64,
}
