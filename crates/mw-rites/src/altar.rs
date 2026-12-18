use crate::{RiteError, RiteState};
use serde::{Deserialize, Serialize};
pub const ALTAR_RADIUS: u32 = 8;
#[derive(Debug, Clone, Copy)]
pub struct Plant {
    pub count: u32,
    pub weight: u32,
}
/// Supply one total per species within the altar's scan radius.
pub fn altar_score(plants: &[Plant]) -> u32 {
    plants.iter().fold(0u32, |sum, p| {
        sum.saturating_add(p.count.min(6).saturating_mul(p.weight))
    })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvAltar {
    score: u32,
    milli: u64,
}
impl RiteState for EnvAltar {
    fn valid(&self) -> bool {
        self.milli <= 1000 * u64::from(self.cap())
    }
}
impl EnvAltar {
    pub fn new(plants: &[Plant]) -> Self {
        Self {
            score: altar_score(plants),
            milli: 0,
        }
    }
    pub fn update(&mut self, plants: &[Plant]) {
        self.score = altar_score(plants);
        self.step(0);
    }
    pub fn cap(&self) -> u32 {
        self.score.saturating_mul(100)
    }
    pub fn regen_per_s(&self) -> u32 {
        self.score
    }
    pub fn cur(&self) -> u32 {
        (self.milli / 1000) as u32
    }
    pub fn step(&mut self, dt_ms: u64) {
        let gain = dt_ms.saturating_mul(u64::from(self.score));
        self.milli = self
            .milli
            .saturating_add(gain)
            .min(1000 * u64::from(self.cap()));
    }
    pub fn spend(&mut self, amount: u32) -> Result<(), RiteError> {
        if self.cur() < amount {
            return Err(RiteError::Insufficient(amount - self.cur()));
        }
        self.milli -= u64::from(amount) * 1000;
        Ok(())
    }
    /// An unattainable amount takes unbounded time.
    pub fn wait_ms(&self, amount: u32) -> u64 {
        if self.cur() >= amount {
            return 0;
        }
        if amount > self.cap() {
            return u64::MAX;
        }
        (u64::from(amount) * 1000 - self.milli).div_ceil(self.score.into())
    }
}
pub fn circle_tier(radius: u32) -> u8 {
    match radius {
        0..=2 => 0,
        3..=4 => 1,
        5..=6 => 2,
        _ => 3,
    }
}
pub fn check_circle(radius: u32, need_tier: u8) -> Result<(), RiteError> {
    if circle_tier(radius) < need_tier {
        return Err(RiteError::TierTooLow(format!(
            "需要半径 {} 以上的法阵",
            2 * u32::from(need_tier) + 1
        )));
    }
    Ok(())
}
