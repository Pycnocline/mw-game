//! 分区同步的累计计数。按实际编码成功的区块记录计，不把首次订阅或续页算成回退。
use super::{ChunkReply, Item, PartitionService, Payload, Status};
use crate::sync::{PartHistoryStats, PartStoreStats};

/// 世界内的同步指标。增量回退率为 `fallbacks / reads`，无已同步读取时不计算。
#[derive(Debug, Clone, Copy, Default)]
pub struct PartitionStats {
    /// 已处理的已同步读取次数，含无变化的 Current，不含拒绝、推迟与续页。
    pub reads: u64,
    /// 已同步读取中改发全量快照的次数。
    pub fallbacks: u64,
    /// 首次订阅或回退所发的快照首页数。
    pub snapshots: u64,
    /// 历史计费与淘汰。
    pub history: PartHistoryStats,
    /// 暂存计费、拒绝和重启次数。
    pub store: PartStoreStats,
}

impl PartitionStats {
    pub(super) fn record(&mut self, q: &Item, r: &ChunkReply) {
        if q.snapshot != 0 || matches!(r.status, Status::Deferred | Status::NoAccess) {
            return;
        }
        let snapshot = matches!(r.payload, Some(Payload::Snapshot { .. }));
        self.snapshots += u64::from(snapshot);
        if q.stream_epoch != 0 {
            self.reads += 1;
            self.fallbacks += u64::from(snapshot);
        }
    }
}

impl PartitionService {
    /// 读取这一时刻的同步统计，不触发过期扫描或清空计数。
    pub fn stats(&self) -> PartitionStats {
        let st = self.lock();
        PartitionStats {
            history: st.history.stats(),
            store: st.store.stats(),
            ..st.stats
        }
    }
}
