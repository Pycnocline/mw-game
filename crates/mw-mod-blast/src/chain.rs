//! 连锁的节奏：波点着的炸药按离起爆点的远近排队，一圈圈往外炸。
//!
//! 到期步只由起爆点、炸药位置和传播速度决定，与波多强、一步算多少格、帧率都无关，
//! 所以单机、服务端和读档后看到的是同一个过程。位置散列出的小抖动让波前不是一个光滑的球面。

use crate::{BlastState, Pos, STEP_MS};
use mw_runtime::hash_bits;

/// 连锁默认每秒往外传多少格。
pub const DEFAULT_SPEED: u16 = 4;
/// 可设的最快传播速度，格每秒。
pub const MAX_SPEED: u16 = 200;
/// 同时记着的起爆点个数，再多的丢掉最早的。
pub(crate) const MAX_ORIGINS: usize = 8;
/// 抖动的步数范围。
const JITTER: u64 = 8;

/// 位置的固定散列，各平台结果相同。
fn scatter(p: Pos) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for v in p {
        h = (h ^ u64::from(hash_bits(v))).wrapping_mul(0x0100_0000_01b3);
    }
    h >> 17
}

/// 两格的直线距离，向下取整。
fn distance(a: Pos, b: Pos) -> u64 {
    let square = |i: usize| u64::from(a[i].abs_diff(b[i])).saturating_pow(2);
    let sum = (0..3).map(square).fold(0u64, u64::saturating_add);
    // 整数开方：逐位试，不经过浮点。
    let mut root = 0u64;
    for bit in (0..32).rev() {
        let next = root | 1 << bit;
        if next.saturating_mul(next) <= sum {
            root = next;
        }
    }
    root
}

impl BlastState {
    /// 设定连锁每秒往外传多少格，夹在 1 到 [`MAX_SPEED`] 之间。只影响之后点着的。
    pub fn set_speed(&mut self, cells_per_second: u16) {
        self.speed = cells_per_second.clamp(1, MAX_SPEED);
    }

    /// 连锁每秒往外传多少格。
    pub fn speed(&self) -> u16 {
        match self.speed {
            0 => DEFAULT_SPEED,
            v => v,
        }
    }

    /// 记下一处点火：连锁从这里开始往外算。
    pub(crate) fn add_origin(&mut self, p: Pos, at: u64) {
        if self.origins.len() >= MAX_ORIGINS {
            self.origins.remove(0);
        }
        self.origins.push((p, at));
    }

    /// 波刚点着的 `p` 该在第几步起爆。
    pub(crate) fn chain_due(&self, p: Pos) -> u64 {
        let jitter = scatter(p) % JITTER;
        let rate = u64::from(self.speed());
        let front = self.origins.iter().map(|&(origin, start)| {
            let travel = distance(origin, p).saturating_mul(1000 / STEP_MS) / rate;
            start.saturating_add(travel).saturating_add(jitter)
        });
        // 波到得比连锁晚（绕墙、等区块）时也隔两步再炸，先闪一下。
        front.min().unwrap_or(0).max(self.steps + 2 + jitter % 4)
    }
}
