//! 饱食度、饱和度与按活动累计消耗的定点整数规则。
//!
//! 饱和度按毫点（1 点 = 1000 毫点）记录，消耗值按微点（1 点 = 1_000_000 微点）记录，
//! 确保每毫米移动消耗在整数运算下精确可加、跨平台确定性一致。

use crate::Category;

/// 饱腹条上限（整数点数，HUD 上显示为 10 格，每格 2 点）。
pub const MAX_FOOD: u8 = 20;
/// 1 饱和度点对应的毫点数。
pub const MILLI: u32 = 1_000;
/// 1 消耗点对应的微点数。
pub const MICRO: u32 = 1_000_000;
/// 饱和度上限（毫点，20.0 点）。
pub const MAX_SATURATION: u32 = MAX_FOOD as u32 * MILLI;
/// 新角色与重生时的初始饱和度（毫点，5.0 点）。
pub const INITIAL_SATURATION: u32 = 5 * MILLI;
/// 每累计 4.0 点消耗（微点）扣减 1 点饱和度或饱食度。
pub const EXHAUSTION_STEP: u32 = 4 * MICRO;
/// 触发快速自然回血所需的饱食度下限。
pub const FAST_REGEN_FOOD: u8 = 20;
/// 触发常规自然回血所需的饱食度下限。
pub const NORMAL_REGEN_FOOD: u8 = 18;
/// 允许疾跑的饱食度下限（`<= 6` 禁疾跑）。
pub const SPRINT_MIN_FOOD: u8 = 7;

/// 当前饱食与饱和状态允许的自然回血档位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegenMode {
    /// 停止自然回血（`food < 18`）。
    None,
    /// 常规回血（`food >= 18`，每 4 s 回 1 点）。
    Normal,
    /// 快速回血（`food == 20 && saturation > 0`，每 0.5 s 回 1 点）。
    Fast,
}

/// 各项活动的消耗系数表（单位：微点，1 点 = 1_000_000 微点）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExhaustionRates {
    /// 疾跑每水平移动 1 毫米（默认 100 → 0.1 / 格）。
    pub sprint_per_mm: u32,
    /// 游泳每水中移动 1 毫米（默认 10 → 0.01 / 格）。
    pub swim_per_mm: u32,
    /// 普通跳跃一次（默认 50_000 → 0.05）。
    pub jump: u32,
    /// 疾跑跳跃一次（默认 200_000 → 0.20）。
    pub sprint_jump: u32,
    /// 成功破坏一个方块（默认 5_000 → 0.005）。
    pub block_break: u32,
    /// 近战命中一次生物（默认 100_000 → 0.10）。
    pub attack: u32,
    /// 受到一次非饥饿伤害（默认 100_000 → 0.10）。
    pub hurt: u32,
    /// 自然回复 1 点生命（默认 6_000_000 → 6.0）。
    pub heal_point: u32,
}

impl Default for ExhaustionRates {
    fn default() -> Self {
        Self {
            sprint_per_mm: 100,
            swim_per_mm: 10,
            jump: 50_000,
            sprint_jump: 200_000,
            block_break: 5_000,
            attack: 100_000,
            hurt: 100_000,
            heal_point: 6_000_000,
        }
    }
}

/// 一段内累计的离散活动量，只依赖位移毫米数与动作计数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Activity {
    /// 疾跑水平移动距离（毫米）。
    pub sprint_mm: u32,
    /// 水中游泳移动距离（毫米）。
    pub swim_mm: u32,
    /// 普通跳跃次数。
    pub jumps: u32,
    /// 疾跑跳跃次数。
    pub sprint_jumps: u32,
    /// 成功破坏方块数。
    pub blocks_broken: u32,
    /// 近战命中次数。
    pub attacks: u32,
    /// 受到非饥饿伤害次数。
    pub damage_taken: u32,
    /// 自然回复生命点数。
    pub healed: u32,
    /// 扩展状态效果等额外附加消耗（微点）。
    pub extra_micro: u32,
}

impl Activity {
    /// 是否没有任何活动量。
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// 合并另一段活动量（饱和相加）。
    pub fn merge(&mut self, other: &Self) {
        self.sprint_mm = self.sprint_mm.saturating_add(other.sprint_mm);
        self.swim_mm = self.swim_mm.saturating_add(other.swim_mm);
        self.jumps = self.jumps.saturating_add(other.jumps);
        self.sprint_jumps = self.sprint_jumps.saturating_add(other.sprint_jumps);
        self.blocks_broken = self.blocks_broken.saturating_add(other.blocks_broken);
        self.attacks = self.attacks.saturating_add(other.attacks);
        self.damage_taken = self.damage_taken.saturating_add(other.damage_taken);
        self.healed = self.healed.saturating_add(other.healed);
        self.extra_micro = self.extra_micro.saturating_add(other.extra_micro);
    }

    /// 按给定系数计算总消耗（微点）。
    pub fn cost_micro(&self, rates: &ExhaustionRates) -> u64 {
        let mut total = u64::from(self.extra_micro);
        total = total.saturating_add(u64::from(self.sprint_mm) * u64::from(rates.sprint_per_mm));
        total = total.saturating_add(u64::from(self.swim_mm) * u64::from(rates.swim_per_mm));
        total = total.saturating_add(u64::from(self.jumps) * u64::from(rates.jump));
        total = total.saturating_add(u64::from(self.sprint_jumps) * u64::from(rates.sprint_jump));
        total = total.saturating_add(u64::from(self.blocks_broken) * u64::from(rates.block_break));
        total = total.saturating_add(u64::from(self.attacks) * u64::from(rates.attack));
        total = total.saturating_add(u64::from(self.damage_taken) * u64::from(rates.hurt));
        total = total.saturating_add(u64::from(self.healed) * u64::from(rates.heal_point));
        total
    }

    /// 按百分比倍率缩放总消耗（供后续状态效果如消化不良/饱腹增益接入）。
    pub fn cost_micro_scaled(&self, rates: &ExhaustionRates, scale_pct: u32) -> u64 {
        let raw = u128::from(self.cost_micro(rates)) * u128::from(scale_pct) / 100;
        raw.min(u128::from(u64::MAX)) as u64
    }
}

/// 物品未显式声明饱和度时，按饱足点与营养类别推导默认饱和度（毫点）。
pub fn default_saturation_milli(satiety: u32, groups: &[Category]) -> u32 {
    let factor = if groups
        .iter()
        .any(|c| matches!(c, Category::MeatEgg | Category::Grain | Category::Dairy))
    {
        1_200
    } else if groups
        .iter()
        .any(|c| matches!(c, Category::Produce | Category::PlantProtein))
    {
        600
    } else {
        800
    };
    satiety.saturating_mul(factor).min(MAX_SATURATION)
}
