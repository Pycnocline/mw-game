//! 单个玩家的体征记录：`mw-vitals` 快照加残余毫秒与死亡序号。

use mw_vitals::{Snapshot, Vitals, VitalsConfig};

/// 单个玩家的体征，纯数据，不含配置（配置由状态表统一持有）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VitalsRec {
    /// `mw-vitals` 的全部动态字段。
    pub snap: Snapshot,
    /// 不足一个步长的残余毫秒，见 [`crate::STEP_MS`]。
    pub carry_ms: u32,
    /// 已发生的死亡次数，只增不减；第 `n` 次死亡的序号为 `n`。
    pub death_seq: u64,
}

impl VitalsRec {
    /// 满生命、满氧气的新记录。
    pub fn fresh(cfg: &VitalsConfig) -> Self {
        Self::from_vitals(&Vitals::new(cfg.clone()), 0, 0)
    }

    pub(crate) fn from_vitals(v: &Vitals, carry_ms: u32, death_seq: u64) -> Self {
        Self {
            snap: v.snapshot(),
            carry_ms,
            death_seq,
        }
    }

    pub(crate) fn vitals(&self, cfg: &VitalsConfig) -> Vitals {
        Vitals::from_snapshot(cfg.clone(), &self.snap)
    }

    /// 当前生命点数。
    pub fn health(&self) -> u32 {
        self.snap.health
    }

    /// 剩余氧气，毫秒。
    pub fn air_ms(&self) -> u32 {
        self.snap.air_ms
    }

    /// 是否已死亡。
    pub fn is_dead(&self) -> bool {
        self.snap.dead
    }

    /// 是否免伤（创造模式）。
    pub fn creative(&self) -> bool {
        self.snap.invulnerable
    }
}
