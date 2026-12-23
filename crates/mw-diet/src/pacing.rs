use crate::{
    Activity, ExhaustionRates, RegenMode, EXHAUSTION_STEP, FAST_REGEN_FOOD, INITIAL_SATURATION,
    MAX_FOOD, MILLI, NORMAL_REGEN_FOOD, SPRINT_MIN_FOOD,
};

/// 历史饮食强度枚举（为存档与配置兼容保留；运行规则已统一为双层活动消耗）。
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
    /// 全部强度统一返回生存双层预设：上限 20，不按时间被动衰减。
    pub fn preset(self) -> Preset {
        Preset {
            bar_max: Some(MAX_FOOD),
            decay_ms: None,
            zero: ZeroEffect::NoRegenNoSprint,
            satiety_percent: 100,
            crop_stage_percent: 100,
            pen_cycle_percent: 100,
        }
    }

    /// 饮食强度已统一，不再支持切换。
    pub fn can_change_to(self, _to: Intensity) -> bool {
        false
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

/// 双层饱食状态：可见饱食度 `bar`、隐藏饱和度 `saturation`（毫点）、隐藏消耗 `exhaustion`（微点）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hunger {
    pub bar: u8,
    pub saturation: u32,
    pub(crate) exhaustion: u32,
}

impl Hunger {
    /// 满饱食、初始饱和度（5.0 点）、零消耗。
    pub fn full() -> Self {
        Self {
            bar: MAX_FOOD,
            saturation: INITIAL_SATURATION,
            exhaustion: 0,
        }
    }

    /// 按预设新建满饱食状态。
    pub fn new(_p: &Preset) -> Self {
        Self::full()
    }

    /// 按指定饱食度构造迁移状态：饱和度不超过 `min(bar * 1000, INITIAL_SATURATION)`，消耗归零。
    pub fn with_bar(bar: u8) -> Self {
        let bar = bar.min(MAX_FOOD);
        Self {
            bar,
            saturation: (u32::from(bar) * MILLI).min(INITIAL_SATURATION),
            exhaustion: 0,
        }
    }

    /// 当前隐藏消耗累计值（微点，`0..EXHAUSTION_STEP`）。
    pub fn exhaustion(&self) -> u32 {
        self.exhaustion
    }

    /// 不再按游戏时间被动衰减；消耗一律经 [`Self::exert`] / [`Self::apply_activity`] 结算。
    pub fn tick(&mut self, _p: &Preset, _dt_ms: u64) {}

    /// 进食结算：饱食封顶 20，饱和度封顶 `bar * 1000`。
    pub fn eat_food(&mut self, satiety: u32, saturation_milli: u32) {
        self.bar = u64::from(self.bar)
            .saturating_add(u64::from(satiety))
            .min(u64::from(MAX_FOOD)) as u8;
        let cap = u32::from(self.bar) * MILLI;
        self.saturation = self.saturation.saturating_add(saturation_milli).min(cap);
    }

    /// 以默认系数进食（饱和度 = `satiety * 0.8` 点）。
    pub fn eat(&mut self, _p: &Preset, satiety: u32) {
        self.eat_food(satiety, satiety.saturating_mul(800));
    }

    /// 累计微点消耗；每满 [`EXHAUSTION_STEP`] 扣减 1 点饱和度，饱和度耗尽后再扣 1 点饱食度。
    pub fn exert(&mut self, micro: u64) {
        if micro == 0 || (self.bar == 0 && self.saturation == 0) {
            return;
        }
        let step = u64::from(EXHAUSTION_STEP);
        let mut total = u64::from(self.exhaustion).saturating_add(micro);
        let mut iters = 0u32;
        while total >= step && iters < 40 {
            total -= step;
            iters += 1;
            if self.saturation > 0 {
                self.saturation = self.saturation.saturating_sub(MILLI);
            } else if self.bar > 0 {
                self.bar -= 1;
            } else {
                total = 0;
                break;
            }
        }
        if self.bar == 0 && self.saturation == 0 {
            self.exhaustion = 0;
        } else {
            self.exhaustion = (total % step) as u32;
        }
    }

    /// 结算一段活动量。
    pub fn apply_activity(&mut self, act: &Activity, rates: &ExhaustionRates) {
        self.exert(act.cost_micro(rates));
    }

    /// 当前允许的自然回血模式。
    pub fn regen_mode(&self) -> RegenMode {
        if self.bar >= FAST_REGEN_FOOD && self.saturation > 0 {
            RegenMode::Fast
        } else if self.bar >= NORMAL_REGEN_FOOD {
            RegenMode::Normal
        } else {
            RegenMode::None
        }
    }

    /// 是否因低饱食度禁止疾跑（`bar <= 6`）。
    pub fn sprint_blocked(&self) -> bool {
        self.bar < SPRINT_MIN_FOOD
    }

    /// 是否处于空腹饥饿状态（`bar == 0`）。
    pub fn starving(&self) -> bool {
        self.bar == 0
    }

    /// HUD 饱食图标是否需要抖动警示（饱和度耗尽且正在消耗或饱食度偏低）。
    pub fn shaking(&self) -> bool {
        self.saturation == 0 && (self.bar <= 6 || self.exhaustion > 0)
    }

    /// 饱食限制状态：兼容既有 [`ZeroEffect`] 语义。
    pub fn zero_effect(&self, _p: &Preset) -> ZeroEffect {
        if self.sprint_blocked() {
            ZeroEffect::NoRegenNoSprint
        } else if self.regen_mode() == RegenMode::None {
            ZeroEffect::NoRegen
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
