use crate::{millis, RiteError, RiteState, Vec10, CAST, FLOW, TOUGH};
use serde::{Deserialize, Serialize};
pub const CORE_CAP: u32 = 500;
pub const CORE_REGEN: u32 = 3;
pub const CORE_MAX: u32 = 2;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoneCores {
    pub base_cap: u32,
    pub base_regen: u32,
    pub cores: u32,
}
impl RiteState for ZoneCores {
    fn valid(&self) -> bool {
        self.cores <= CORE_MAX
    }
}
impl ZoneCores {
    pub fn place(&mut self) -> Result<(), RiteError> {
        if self.cores >= CORE_MAX {
            return Err(RiteError::Full("本区谐场核已达上限".into()));
        }
        self.cores += 1;
        Ok(())
    }
    pub fn remove(&mut self, cur: u32) -> u32 {
        self.cores = self.cores.saturating_sub(1);
        cur.min(self.cap())
    }
    pub fn cap(&self) -> u32 {
        self.base_cap
            .saturating_add(self.cores.saturating_mul(CORE_CAP))
    }
    pub fn regen(&self) -> u32 {
        self.base_regen
            .saturating_add(self.cores.saturating_mul(CORE_REGEN))
    }
    pub fn time_to_empty_ms(&self, cur: u32, drain_per_s: u32) -> Option<u64> {
        (drain_per_s > self.regen())
            .then(|| millis(cur.min(self.cap()), drain_per_s - self.regen()))
    }
}
pub fn node_recipe_ok(
    stability: u32,
    infuse: &Vec10,
    has_stabilizer: bool,
) -> Result<(), RiteError> {
    if stability < 70 {
        return Err(RiteError::TierTooLow("稳定度需要达到 70".into()));
    }
    if !has_stabilizer {
        return Err(RiteError::Refused("缺稳频元件".into()));
    }
    for (i, n) in [(FLOW, 200), (TOUGH, 80), (CAST, 80)] {
        if infuse[i] < n {
            return Err(RiteError::Insufficient(n - infuse[i]));
        }
    }
    Ok(())
}
