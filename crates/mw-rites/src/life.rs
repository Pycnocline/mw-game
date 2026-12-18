use crate::{millis, RiteData, RiteError, RiteState, Runes};
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AltarTier {
    T1,
    T2,
    T3,
}
pub fn rune_slots(t: AltarTier) -> u32 {
    match t {
        AltarTier::T1 => 0,
        AltarTier::T2 => 8,
        AltarTier::T3 => 12,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Altar {
    rules: Runes,
    tier: AltarTier,
    cap: u32,
    speed: u32,
}
impl RiteState for Altar {
    fn valid(&self) -> bool {
        self.rules.valid() && self.cap.saturating_add(self.speed) <= rune_slots(self.tier)
    }
}
impl Altar {
    pub fn new(tier: AltarTier, cap_runes: u32, speed_runes: u32) -> Result<Self, RiteError> {
        Self::with_runes(tier, cap_runes, speed_runes, RiteData::builtin().runes)
    }
    pub fn with_runes(
        tier: AltarTier,
        cap_runes: u32,
        speed_runes: u32,
        rules: Runes,
    ) -> Result<Self, RiteError> {
        let a = Self {
            rules,
            tier,
            cap: cap_runes,
            speed: speed_runes,
        };
        if !a.valid() {
            return Err(RiteError::Full("符文槽已满".into()));
        }
        Ok(a)
    }
    pub fn cap_ml(&self) -> u32 {
        10_000 + self.cap * self.rules.capacity_ml
    }
    pub fn speed_per_s(&self) -> u32 {
        20 + self.speed * self.rules.speed_per_s
    }
    /// The stored portion runs first. Only then does the supply-limited phase begin.
    pub fn run_ms(&self, cost_ml: u32, stored: u32, inflow_per_s: u32) -> u64 {
        let fast = stored.min(self.cap_ml()).min(cost_ml);
        let rate = self.speed_per_s();
        if inflow_per_s >= rate {
            return millis(cost_ml, rate);
        }
        millis(fast, rate).saturating_add(millis(cost_ml - fast, inflow_per_s))
    }
}
pub fn account_cap(orb: u8) -> u32 {
    match orb {
        1 => 5_000,
        2 => 25_000,
        3 => 125_000,
        _ => 0,
    }
}
pub fn reactor_ml(units: u32) -> u32 {
    20u32.saturating_mul(units)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Account {
    orb: u8,
    milli_ml: u64,
    started: bool,
}
impl RiteState for Account {
    fn valid(&self) -> bool {
        account_cap(self.orb) > 0 && self.milli_ml <= u64::from(account_cap(self.orb)) * 1000
    }
}
impl Account {
    pub fn new(orb: u8, stored_ml: u32) -> Result<Self, RiteError> {
        let a = Self {
            orb,
            milli_ml: u64::from(stored_ml) * 1000,
            started: false,
        };
        if !a.valid() {
            return Err(RiteError::NoCapacity);
        }
        Ok(a)
    }
    pub fn balance_ml(&self) -> u32 {
        (self.milli_ml / 1000) as u32
    }
    pub fn deposit(&mut self, ml: u32) -> Result<(), RiteError> {
        let total = self.milli_ml + u64::from(ml) * 1000;
        if total > u64::from(account_cap(self.orb)) * 1000 {
            return Err(RiteError::NoCapacity);
        }
        self.milli_ml = total;
        Ok(())
    }
    pub fn start_zone(&mut self) -> Result<(), RiteError> {
        if self.started {
            return Err(RiteError::Refused("区域装置已经启动".into()));
        }
        self.milli_ml = self
            .milli_ml
            .checked_sub(5_000_000)
            .ok_or_else(|| RiteError::Refused("生质账户不足".into()))?;
        self.started = true;
        Ok(())
    }
    /// True if still operating at the end of this interval. Refill to resume.
    pub fn tick_upkeep(&mut self, dt_ms: u64) -> bool {
        if !self.started {
            return false;
        }
        self.milli_ml = self.milli_ml.saturating_sub(dt_ms.saturating_mul(10));
        self.milli_ml > 0
    }
}
