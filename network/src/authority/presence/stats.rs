//! 移动核对拒绝原因的分类与原子累计计数，供开发排查与测试核验。
use std::sync::atomic::{AtomicU64, Ordering};

/// 移动核对被拒绝的原因分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RejectReason {
    /// 超出速度预算或运动模式/速度声明不合法。
    Speed,
    /// 方块碰撞、附着空间阻挡或未载入区块。
    Collision,
    /// 越界、元数据、参考系或权限等其他规则失败。
    Other,
}

/// 移动核对拒绝原因累计快照。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MoveRejectCounts {
    /// 限速或越权速度声明拒绝次数。
    pub speed: u64,
    /// 碰撞或区块缺失拒绝次数。
    pub collision: u64,
    /// 其他原因拒绝次数。
    pub other: u64,
}

impl MoveRejectCounts {
    /// 累计被拒绝的总次数。
    pub fn total(&self) -> u64 {
        self.speed
            .saturating_add(self.collision)
            .saturating_add(self.other)
    }
}

/// 供权威模拟线程与服务句柄共享的原子拒绝计数。
#[derive(Default)]
pub(in crate::authority) struct RejectCounters {
    speed: AtomicU64,
    collision: AtomicU64,
    other: AtomicU64,
}

impl RejectCounters {
    /// 按原因累加一次拒绝计数。
    pub(super) fn record(&self, reason: RejectReason) {
        let slot = match reason {
            RejectReason::Speed => &self.speed,
            RejectReason::Collision => &self.collision,
            RejectReason::Other => &self.other,
        };
        slot.fetch_add(1, Ordering::Relaxed);
    }

    /// 读取当前累计快照。
    pub(in crate::authority) fn snapshot(&self) -> MoveRejectCounts {
        MoveRejectCounts {
            speed: self.speed.load(Ordering::Relaxed),
            collision: self.collision.load(Ordering::Relaxed),
            other: self.other.load(Ordering::Relaxed),
        }
    }
}
