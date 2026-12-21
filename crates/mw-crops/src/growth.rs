use crate::{stage_ms, tol_bonus, yield_percent, CropDef, Traits};
use mw_genome::{Accum, Climate, EnvMiss, Payout};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Start,
    Growing,
    Ripe,
    // A final stage may extend beyond the representable game clock.
    Beyond,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Growth {
    pub crop: u16,
    pub traits: Traits,
    pub stage: u8,
    pub at: u64,
    pub phase: Phase,
    pub acc: Accum,
}

impl Growth {
    pub fn new(crop: u16, traits: Traits, at: u64) -> Self {
        Self {
            crop,
            traits,
            stage: 1,
            at,
            phase: Phase::Start,
            acc: Accum::default(),
        }
    }
    pub fn climate(&self, def: &CropDef, c: Climate) -> Result<(), Vec<EnvMiss>> {
        def.window.widened(tol_bonus(self.traits.resist)).check(c)
    }
    pub fn complete(&mut self, def: &CropDef) {
        if self.phase == Phase::Growing {
            if self.stage >= def.stages {
                self.phase = Phase::Ripe;
            } else {
                self.stage += 1;
                self.phase = Phase::Start;
            }
        }
    }
    pub fn begin(&mut self, def: &CropDef, at: u64, pacing: u32) {
        let duration = stage_ms(def.stage_ms, self.traits.growth, pacing).max(1);
        if let Some(due) = at.checked_add(u64::from(duration)) {
            self.at = due;
            self.phase = Phase::Growing;
        } else {
            self.at = u64::MAX;
            self.phase = Phase::Beyond;
        }
    }
    pub fn reap(&mut self, def: &CropDef, count: u8) -> Payout {
        self.reap_bonus(def, count, 0)
    }
    /// 同 [`Self::reap`]，工效另加 `bonus_points` 个百分点。
    pub fn reap_bonus(&mut self, def: &CropDef, count: u8, bonus_points: u32) -> Payout {
        let rate = def.rate_milli * u32::from(count);
        let percent = yield_percent(self.traits.fruit) + bonus_points;
        let payout = match def.cap_items {
            Some(cap) => self.acc.add_capped(rate, percent, cap * u32::from(count)),
            None => Payout {
                items: self.acc.add(rate, percent, 1),
                discarded: 0,
            },
        };
        self.stage = 1;
        self.phase = Phase::Start;
        payout
    }
}
