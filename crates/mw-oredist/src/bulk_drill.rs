//! 批量钻机：矿根上按整批结算的大产量钻机（终局供料，数值暂定）。
//!
//! 与 [`crate::world_ore::Drill`] 一样放在矿根上、不挖方块，区别是一次算出一整批：
//! 每次推进只做成分个数次运算，与产量大小无关。成分按累计产量整数分配，
//! 所以分段推进、读档恢复和一次推进到底的结果相同。
#![deny(missing_docs)]

/// 一、二、三型批量钻机每秒产出的矿石件数。其余等级返回 `None`。
pub fn bulk_rate(tier: u8) -> Option<u64> {
    match tier {
        1 => Some(1_000),
        2 => Some(10_000),
        3 => Some(100_000),
        _ => None,
    }
}

/// 一台批量钻机。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BulkDrill {
    rate: u64,
    weights: Vec<u32>,
    produced: u64,
    /// 不足一件的部分，单位千分之一件。
    carry_milli: u64,
}

impl BulkDrill {
    /// 按等级与成分权重建一台从零开始的钻机；等级非法或权重全零返回 `None`。
    pub fn new(tier: u8, weights: &[u32]) -> Option<Self> {
        Self::restore(tier, weights, 0, 0)
    }

    /// 由存档的累计产量与余数恢复；余数不足一件，否则返回 `None`。
    pub fn restore(tier: u8, weights: &[u32], produced: u64, carry_milli: u64) -> Option<Self> {
        let rate = bulk_rate(tier)?;
        if weights.iter().all(|&w| w == 0) || carry_milli >= 1000 {
            return None;
        }
        Some(Self {
            rate,
            weights: weights.to_vec(),
            produced,
            carry_milli,
        })
    }

    /// 推进游戏时间，返回各成分这一批的件数（与权重表同序）。
    ///
    /// `room` 是缓冲还能收下的总件数；装不下的部分不产出也不记账。
    pub fn advance(&mut self, dt_ms: u64, room: u64) -> Vec<u64> {
        let milli = u128::from(self.rate) * u128::from(dt_ms) + u128::from(self.carry_milli);
        let due = milli / 1000;
        self.carry_milli = (milli % 1000) as u64;
        let batch = due.min(u128::from(room)) as u64;
        let before = self.shares(self.produced);
        self.produced = self.produced.saturating_add(batch);
        let after = self.shares(self.produced);
        after.iter().zip(before).map(|(a, b)| a - b).collect()
    }

    /// 累计产出 `total` 件时各成分分到多少：按权重前缀取整，各项之和恰为 `total`。
    fn shares(&self, total: u64) -> Vec<u64> {
        let sum: u128 = self.weights.iter().map(|&w| u128::from(w)).sum();
        let mut prefix = 0u128;
        let mut given = 0u64;
        self.weights
            .iter()
            .map(|&w| {
                prefix += u128::from(w);
                let upto = (u128::from(total) * prefix / sum) as u64;
                let share = upto - given;
                given = upto;
                share
            })
            .collect()
    }

    /// 累计产出件数。
    pub fn produced(&self) -> u64 {
        self.produced
    }

    /// 不足一件的余数，单位千分之一件。
    pub fn carry_milli(&self) -> u64 {
        self.carry_milli
    }
}
