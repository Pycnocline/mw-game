//! 汇聚度：连续开工慢慢攒高，停机超过宽限后慢慢退回。决定下一批用多少催化液、功率和并行几倍。
//!
//! 按毫秒记账：攒满要连续开工 2 小时；停机前 1 分钟不掉，之后按两倍速度退，满值 1 小时掉光。
//! 只依赖调用方给的游戏时间，分几段推进结果相同。

/// 攒满所需的连续开工时间，毫秒。
pub const BUILD_MS: u64 = 7_200_000;
/// 停机后不掉的宽限，毫秒。
pub const GRACE_MS: u64 = 60_000;
/// 点了“停得住”节点时的宽限，毫秒。
pub const LONG_GRACE_MS: u64 = 600_000;
/// 停机时每毫秒退回的量（开工时每毫秒攒 1）。
const DRAIN_PER_MS: u64 = 2;

/// 一座熔炉的汇聚度账。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Focus {
    /// 攒下的开工时间，`0..=BUILD_MS`。
    pub charge_ms: u64,
    /// 本次已经停了多久。
    pub idle_ms: u64,
}

impl Focus {
    /// 开工 `dt_ms`。
    pub fn run(&mut self, dt_ms: u64) {
        self.idle_ms = 0;
        self.charge_ms = self.charge_ms.saturating_add(dt_ms).min(BUILD_MS);
    }

    /// 停机 `dt_ms`。
    pub fn rest(&mut self, dt_ms: u64) {
        self.rest_after(dt_ms, GRACE_MS);
    }

    /// 停机 `dt_ms`，一次停机的前 `grace_ms` 不掉。
    pub fn rest_after(&mut self, dt_ms: u64, grace_ms: u64) {
        let before = self.idle_ms.saturating_sub(grace_ms);
        self.idle_ms = self.idle_ms.saturating_add(dt_ms);
        let lost = self.idle_ms.saturating_sub(grace_ms) - before;
        self.charge_ms = self
            .charge_ms
            .saturating_sub(lost.saturating_mul(DRAIN_PER_MS));
    }

    /// 汇聚度，千分之几。
    pub fn permille(&self) -> u16 {
        (self.charge_ms.min(BUILD_MS) * 1_000 / BUILD_MS) as u16
    }
}
