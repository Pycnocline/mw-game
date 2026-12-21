//! 堵住的线按边界相位计数，推算逐线轮询会有的回调。
use crate::fluid::TICK_MS;

/// 每个相位上堵住的线数。
pub(super) struct Phases([u32; TICK_MS as usize]);

impl Default for Phases {
    fn default() -> Self {
        Self([0; TICK_MS as usize])
    }
}

impl Phases {
    pub(super) fn add(&mut self, phase: u8) {
        self.0[usize::from(phase)] += 1;
    }

    pub(super) fn remove(&mut self, phase: u8) {
        self.0[usize::from(phase)] -= 1;
    }

    /// 晚于 `last`、早于 `now` 的最近一个有线堵住的边界，没有就是 `last`。
    pub(super) fn latest(&self, last: u64, now: u64) -> u64 {
        let ago = (1..=TICK_MS).take_while(|ago| last + ago < now);
        let mut times = ago.map(|ago| now - ago);
        times
            .find(|t| self.0[(t % TICK_MS) as usize] > 0)
            .unwrap_or(last)
    }
}
