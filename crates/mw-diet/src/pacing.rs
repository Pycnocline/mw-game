#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Intensity {
    Relaxed,
    Standard,
    Strict,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZeroEffect {
    None,
    NoRegen,
    NoRegenNoSprint,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preset {
    pub bar_max: Option<u8>,
    pub decay_ms: Option<u32>,
    pub zero: ZeroEffect,
    pub satiety_percent: u32,
    pub crop_stage_percent: u32,
    pub pen_cycle_percent: u32,
}
impl Intensity {
    pub fn preset(self) -> Preset {
        let (bar_max, decay_ms, zero, satiety_percent, pace) = match self {
            Self::Relaxed => (None, None, ZeroEffect::None, 100, 100),
            Self::Standard => (Some(20), Some(240000), ZeroEffect::NoRegen, 100, 100),
            Self::Strict => (Some(20), Some(120000), ZeroEffect::NoRegenNoSprint, 75, 150),
        };
        Preset {
            bar_max,
            decay_ms,
            zero,
            satiety_percent,
            crop_stage_percent: pace,
            pen_cycle_percent: pace,
        }
    }
    pub fn can_change_to(self, to: Intensity) -> bool {
        to <= self
    }
}

pub fn effective_satiety(base: u32, p: &Preset) -> u32 {
    let value = u64::from(base) * u64::from(p.satiety_percent) / 100;
    value.clamp(u64::from(base > 0), u64::from(u32::MAX)) as u32
}

pub(crate) fn decay(acc_ms: &mut u32, dt: u64, period: u32) -> u8 {
    let period = u64::from(period);
    let carry = u64::from(*acc_ms) + dt % period;
    *acc_ms = (carry % period) as u32;
    (dt / period + carry / period).min(255) as u8
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HungerStatus {
    Full,
    Slight,
    Hungry,
    VeryHungry,
    Empty,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hunger {
    pub bar: u8,
    pub(crate) acc_ms: u32,
}
impl Hunger {
    pub fn new(p: &Preset) -> Self {
        Self {
            bar: p.bar_max.unwrap_or(0),
            acc_ms: 0,
        }
    }
    pub fn tick(&mut self, p: &Preset, dt_ms: u64) {
        if let Some(period) = p.decay_ms.filter(|&n| n != 0) {
            self.bar = self
                .bar
                .saturating_sub(decay(&mut self.acc_ms, dt_ms, period));
        }
    }
    /// Pass the value already adjusted by effective_satiety.
    pub fn eat(&mut self, p: &Preset, satiety: u32) {
        if let Some(max) = p.bar_max {
            self.bar = (u64::from(self.bar) + u64::from(satiety)).min(u64::from(max)) as u8;
        }
    }
    pub fn zero_effect(&self, p: &Preset) -> ZeroEffect {
        if self.bar == 0 && p.bar_max.is_some() {
            p.zero
        } else {
            ZeroEffect::None
        }
    }
    pub fn status(&self, p: &Preset) -> Option<HungerStatus> {
        let max = u32::from(p.bar_max?);
        let q = u32::from(self.bar) * 4;
        Some(if q == 0 {
            HungerStatus::Empty
        } else if q >= max * 3 {
            HungerStatus::Full
        } else if q >= max * 2 {
            HungerStatus::Slight
        } else if q >= max {
            HungerStatus::Hungry
        } else {
            HungerStatus::VeryHungry
        })
    }
}
