//! 以全体到期系统的共同周期为边界，准备并原子提交批量结算。
use super::World;
use crate::system::{Node, Wake};

/// 在当前世界状态下已经证明可跳过的整数周期区间。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SteadySpan {
    /// 一个周期的游戏毫秒数。
    pub period_ms: u64,
    /// 先于下一次不确定变化的完整周期数。
    pub max_cycles: u64,
}

/// 只允许读取声明过的快照，禁止在准备跳算时发事件或写入状态。
pub struct SteadyContext<'a> {
    world: &'a World,
    node: &'a Node,
}

impl SteadyContext<'_> {
    /// 跳算前的游戏时刻。
    pub fn now_ms(&self) -> u64 {
        self.world.now_ms
    }

    /// 固定步长。
    pub fn tick_ms(&self) -> u64 {
        u64::from(self.world.tick_ms())
    }

    /// 读取声明过的上游系统的起始快照。
    pub fn read<T: 'static>(&self, name: &str) -> Option<&T> {
        if !self.node.reads.contains(&name) {
            return None;
        }
        self.world.views.get(name)?.1.downcast_ref()
    }
}

fn common_period(a: u64, b: u64) -> Option<u64> {
    let (mut x, mut y) = (a, b);
    while y > 0 {
        (x, y) = (y, x % y);
    }
    (a / x).checked_mul(b)
}

impl World {
    /// 取固定步、所有活跃系统周期的最小公倍数。遇未处理事件或未证明的系统时拒绝。
    pub fn steady_span(&self) -> Option<SteadySpan> {
        let tick = u64::from(self.tick_ms());
        let first = self.now_ms.checked_add(tick)?;
        // 联合结算可能在各系统独立推进前改写资源分配，仅有双方各自的证明还不充分。
        if !self.joints.is_empty() || self.now_ms % tick != 0 || !self.incoming.is_empty() {
            return None;
        }
        let mut period_ms = tick;
        let mut limit = u64::MAX - self.now_ms;
        let mut active = false;
        for node in self.batches.iter().flat_map(|b| &b.nodes) {
            if node.dirty || !node.out.is_empty() {
                return None;
            }
            let Some(due) = node.due else { continue };
            if due > first {
                // 尚未到期的定时器仍须由常规调度执行，绝不跨越它。
                limit = limit.min(due - self.now_ms - 1);
                continue;
            }
            if due < first {
                return None;
            }
            let span = node
                .system
                .steady_span(&SteadyContext { world: self, node })?;
            if span.period_ms == 0 || span.max_cycles == 0 {
                return None;
            }
            active = true;
            period_ms = common_period(period_ms, span.period_ms)?;
            limit = limit
                .min(span.period_ms.saturating_mul(span.max_cycles))
                .min((u64::MAX - node.revision).saturating_mul(tick));
        }
        (active && limit >= period_ms).then_some(SteadySpan {
            period_ms,
            max_cycles: limit / period_ms,
        })
    }

    /// 重新证明当前状态并尝试跳过完整周期。失败时保持世界时钟、修订和所有系统不变。
    pub fn skip_steady(&mut self, ms: u64) -> bool {
        let Some(span) = self.steady_span() else {
            return false;
        };
        if ms == 0 || ms % span.period_ms != 0 || ms / span.period_ms > span.max_cycles {
            return false;
        }
        let tick = u64::from(self.tick_ms());
        let mut pending = Vec::new();
        for (i, batch) in self.batches.iter().enumerate() {
            for (j, node) in batch.nodes.iter().enumerate() {
                if node.due == Some(self.now_ms + tick) {
                    let ctx = SteadyContext { world: self, node };
                    let Some(next) = node.system.steady_after(&ctx, ms) else {
                        return false;
                    };
                    pending.push((i, j, next));
                }
            }
        }
        self.now_ms += ms;
        for (i, j, next) in pending {
            let node = &mut self.batches[i].nodes[j];
            node.system = next;
            node.revision += ms / tick;
            node.next_wake = Wake::EveryTick;
            node.due = self.now_ms.checked_add(tick);
            self.views
                .insert(node.name, (node.revision, node.system.snapshot()));
        }
        true
    }
}
