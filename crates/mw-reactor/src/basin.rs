//! 乏燃料水池：从大堆芯退下来的组件泡在水里，放够时间才凉透，才能装桶贮存或拿去回收。
//!
//! 每件组件单独计时，先进先出。泡着的组件一直在蒸发池水；水不够时整池停表，不损坏、不泄漏，
//! 补上水接着凉。凉透的组件不再耗水，但仍占位置，直到被取走。
//!
//! 水的账目用“份”：一件没凉透的组件每毫秒耗 1 份，1 毫升 = [`PER_ML`] 份。
//! 推进按事件分段，所以一次推进多久都得到同样的结果。
#![warn(missing_docs)]

use std::collections::VecDeque;

use crate::codec::{Dec, DecodeError, Enc};

/// 一池最多放的组件数。待平衡。
pub const BASIN_SLOTS: u64 = 64;
/// 一件组件要泡多久，毫秒。满功率的大堆芯每 250 秒退一件，所以一座堆芯常年占 32 格。待平衡。
pub const COOL_MS: u64 = 8_000_000;
/// 1 毫升水等于多少份，也就是一件组件每秒耗 10 毫升。待平衡。
pub const PER_ML: u64 = 100;

/// 一座水池的状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Basin {
    /// 池子累计有水的时间（毫秒）。
    clock: u64,
    /// 还没凉透的组件：在 `clock` 走到多少时凉透，从早到晚。
    hot: VecDeque<u64>,
    /// 凉透了、等着取走的件数。
    cooled: u64,
}

impl Basin {
    /// 还没凉透的件数。水池的亮度和耗水读它。
    pub fn hot(&self) -> u64 {
        self.hot.len() as u64
    }

    /// 凉透了、可以取走的件数。
    pub fn cooled(&self) -> u64 {
        self.cooled
    }

    /// 还空着几个位置。
    pub fn free(&self) -> u64 {
        BASIN_SLOTS - self.hot() - self.cooled
    }

    /// 离下一件凉透还差多少有水的毫秒，没有在凉的为 `None`。
    pub fn next_ready_ms(&self) -> Option<u64> {
        self.hot.front().map(|at| at - self.clock)
    }

    /// 放入至多 `n` 件刚退下来的组件，返回实放数。
    pub fn put(&mut self, n: u64) -> u64 {
        let put = n.min(self.free());
        self.hot.extend((0..put).map(|_| self.clock + COOL_MS));
        put
    }

    /// 取走至多 `n` 件凉透的组件，返回实取数。
    pub fn take(&mut self, n: u64) -> u64 {
        let take = n.min(self.cooled);
        self.cooled -= take;
        take
    }

    /// 推进 `dt_ms`，至多用掉 `budget` 份水，返回实际用掉的份数。
    pub fn advance(&mut self, mut dt_ms: u64, budget: u64) -> u64 {
        let mut left = budget;
        while let Some(ready) = self.next_ready_ms() {
            let hot = self.hot();
            let t = dt_ms.min(ready).min(left / hot);
            if t == 0 {
                break;
            }
            self.clock += t;
            left -= t * hot;
            dt_ms -= t;
            while self.hot.front() == Some(&self.clock) {
                self.hot.pop_front();
                self.cooled += 1;
            }
        }
        if self.hot.is_empty() {
            // 没有组件在计时，时钟归零，空池的存档就都一样。
            self.clock = 0;
        }
        budget - left
    }

    /// 存档字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new(TAG);
        e.word(self.cooled);
        e.word(self.hot());
        for at in &self.hot {
            e.word(at - self.clock);
        }
        e.finish()
    }

    /// 读回 [`Basin::encode`] 的字节，超出范围的当坏档。
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(bytes, TAG)?;
        let cooled = d.word()?;
        let hot = d.word()?;
        if cooled > BASIN_SLOTS || hot > BASIN_SLOTS - cooled {
            return Err(DecodeError::Invalid);
        }
        let mut waits = VecDeque::new();
        for _ in 0..hot {
            let wait = d.word()?;
            let after = waits.back().copied().unwrap_or(1);
            if !(after..=COOL_MS).contains(&wait) {
                return Err(DecodeError::Invalid);
            }
            waits.push_back(wait);
        }
        d.finish()?;
        Ok(Self {
            clock: 0,
            hot: waits,
            cooled,
        })
    }
}

const TAG: u8 = 10;
