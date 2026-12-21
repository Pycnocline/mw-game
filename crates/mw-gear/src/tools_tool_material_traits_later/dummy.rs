//! 训练木桩：记录每次伤害与每秒伤害，不掉血不反击。

use std::collections::VecDeque;

/// 训练木桩。没有血量，也没有反击；只保留最近 1 秒内的命中来算每秒伤害。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TrainingDummy {
    recent: VecDeque<(u64, u32)>,
    last: Option<u32>,
    total: u64,
}

impl TrainingDummy {
    /// 挨一下：记录这次伤害与游戏毫秒。
    pub fn hit(&mut self, now_ms: u64, damage: u32) {
        self.recent.push_back((now_ms, damage));
        self.last = Some(damage);
        self.total += u64::from(damage);
    }

    /// 最近一次伤害；还没挨过打为 `None`。
    pub fn last_hit(&self) -> Option<u32> {
        self.last
    }

    /// 每秒伤害：`(now_ms - 1000, now_ms]` 内的伤害总和。
    pub fn damage_per_second(&mut self, now_ms: u64) -> u32 {
        while self
            .recent
            .front()
            .is_some_and(|&(t, _)| t + 1000 <= now_ms)
        {
            self.recent.pop_front();
        }
        self.recent
            .iter()
            .filter(|&&(t, _)| t <= now_ms)
            .map(|&(_, d)| d)
            .sum()
    }

    /// 最近 1 秒窗口内尚未清走的命中（毫秒，伤害），按先后顺序，存档用。
    pub fn recent(&self) -> Vec<(u64, u32)> {
        self.recent.iter().copied().collect()
    }

    /// 由存档的各部分还原：窗口内命中、最近一次伤害、累计伤害。
    pub fn from_parts(recent: Vec<(u64, u32)>, last: Option<u32>, total: u64) -> Self {
        Self {
            recent: recent.into(),
            last,
            total,
        }
    }

    /// 累计伤害，只用来比较，不影响木桩。
    pub fn total_damage(&self) -> u64 {
        self.total
    }
}
