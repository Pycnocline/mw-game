//! 动态状态的完整快照，供领域包编码与还原；不含 [`crate::VitalsConfig`]。

use crate::{Vitals, VitalsConfig};

/// [`Vitals`] 的全部动态字段（生命、氧气与各计时器）。数值都以点或毫秒计。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub health: u32,
    pub air_ms: u32,
    pub burning_ms: u32,
    pub invuln_ms: u32,
    pub since_hurt_ms: u32,
    pub regen_ms: u32,
    pub lava_ms: u32,
    pub burn_ms: u32,
    pub drown_ms: u32,
    pub suffocate_ms: u32,
    pub void_ms: u32,
    pub starve_ms: u32,
    pub dead: bool,
    pub invulnerable: bool,
}

impl Vitals {
    /// 取出全部动态字段。
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            health: self.health,
            air_ms: self.air_ms,
            burning_ms: self.burning_ms,
            invuln_ms: self.invuln_ms,
            since_hurt_ms: self.since_hurt_ms,
            regen_ms: self.regen_ms,
            lava_ms: self.lava_ms,
            burn_ms: self.burn_ms,
            drown_ms: self.drown_ms,
            suffocate_ms: self.suffocate_ms,
            void_ms: self.void_ms,
            starve_ms: self.starve_ms,
            dead: self.dead,
            invulnerable: self.invulnerable,
        }
    }

    /// 用配置与快照还原。生命与氧气夹到配置上限，`dead` 一律以生命是否为 0 为准。
    pub fn from_snapshot(cfg: VitalsConfig, s: &Snapshot) -> Self {
        let mut v = Self::new(cfg);
        v.health = s.health.min(v.cfg.max_health);
        v.air_ms = s.air_ms.min(v.cfg.max_air_ms.saturating_mul(10));
        v.burning_ms = s.burning_ms;
        v.invuln_ms = s.invuln_ms;
        v.since_hurt_ms = s.since_hurt_ms;
        v.regen_ms = s.regen_ms;
        v.lava_ms = s.lava_ms;
        v.burn_ms = s.burn_ms;
        v.drown_ms = s.drown_ms;
        v.suffocate_ms = s.suffocate_ms;
        v.void_ms = s.void_ms;
        v.starve_ms = s.starve_ms;
        v.dead = v.health == 0;
        v.invulnerable = s.invulnerable;
        v
    }
}
