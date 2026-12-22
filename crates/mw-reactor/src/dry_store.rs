//! 干式贮存场：凉透的燃料组件装进储运桶，靠空气散热，不用水也不用电，余热顺便发一点电。
//!
//! 每件组件单独计时，先进先出。余热分两段：前半段每秒发 [`STRONG`]，后半段减半，两段一样长。
//! 余热一直在放，电网用不上的就散掉，不会留到以后。放完的组件算陈化，仍占位置，直到被取走。
#![warn(missing_docs)]

use std::collections::VecDeque;

use crate::codec::{Dec, DecodeError, Enc};

/// 一座贮存场最多放的组件数。待平衡。
pub const STORE_SLOTS: u64 = 64;
/// 余热每一段有多长，毫秒。待平衡。
pub const HALF_MS: u64 = 8_000_000;
/// 一件组件从入库到余热放完要多久，毫秒。
pub const LIFE_MS: u64 = 2 * HALF_MS;
/// 前半段一件组件的发电功率，单位/秒；后半段减半。待平衡。
pub const STRONG: u64 = 2;

/// 一座贮存场的状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DryStore {
    /// 贮存场走过的时间（毫秒）。
    clock: u64,
    /// 还有余热的组件：在 `clock` 走到多少时放完，从早到晚。
    warm: VecDeque<u64>,
    /// 余热放完、等着取走的件数。
    aged: u64,
}

impl DryStore {
    /// 还有余热的件数。
    pub fn warm(&self) -> u64 {
        self.warm.len() as u64
    }

    /// 余热放完、可以取走的件数。
    pub fn aged(&self) -> u64 {
        self.aged
    }

    /// 还空着几个位置。
    pub fn free(&self) -> u64 {
        STORE_SLOTS - self.warm() - self.aged
    }

    /// 放入至多 `n` 件凉透的组件，返回实放数。
    pub fn put(&mut self, n: u64) -> u64 {
        let put = n.min(self.free());
        self.warm.extend((0..put).map(|_| self.clock + LIFE_MS));
        put
    }

    /// 取走至多 `n` 件陈化的组件，返回实取数。
    pub fn take(&mut self, n: u64) -> u64 {
        let take = n.min(self.aged);
        self.aged -= take;
        take
    }

    /// 此刻的发电功率，单位/秒。
    pub fn power(&self) -> u64 {
        // 从早到晚排好了序，剩得多过一段的都还在前半段。
        let weak = self.warm.partition_point(|at| at - self.clock <= HALF_MS) as u64;
        (self.warm() - weak) * STRONG + weak * STRONG / 2
    }

    /// 推进 `dt_ms`，把余热放完的组件转成陈化。
    pub fn advance(&mut self, dt_ms: u64) {
        self.clock += dt_ms;
        while self.warm.front().is_some_and(|at| *at <= self.clock) {
            self.warm.pop_front();
            self.aged += 1;
        }
        if self.warm.is_empty() {
            // 没有组件在计时，时钟归零，空场的存档就都一样。
            self.clock = 0;
        }
    }

    /// 存档字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new(TAG);
        e.word(self.aged);
        e.word(self.warm());
        for at in &self.warm {
            e.word(at - self.clock);
        }
        e.finish()
    }

    /// 读回 [`DryStore::encode`] 的字节，超出范围的当坏档。
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(bytes, TAG)?;
        let aged = d.word()?;
        let warm = d.word()?;
        if aged > STORE_SLOTS || warm > STORE_SLOTS - aged {
            return Err(DecodeError::Invalid);
        }
        let mut waits = VecDeque::new();
        for _ in 0..warm {
            let wait = d.word()?;
            let after = waits.back().copied().unwrap_or(1);
            if !(after..=LIFE_MS).contains(&wait) {
                return Err(DecodeError::Invalid);
            }
            waits.push_back(wait);
        }
        d.finish()?;
        Ok(Self {
            clock: 0,
            warm: waits,
            aged,
        })
    }
}

const TAG: u8 = 11;
