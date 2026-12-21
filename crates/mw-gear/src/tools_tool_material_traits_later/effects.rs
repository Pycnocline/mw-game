//! 五种特性的效果。

use super::Trait;

/// 坚韧：每 4 次耗耐久，最后一次不扣。
pub const TOUGH_FREE_EVERY: u32 = 4;
/// 轻巧：效率加成。
pub const LIGHT_EFFICIENCY_BONUS: u32 = 1;
/// 自愈：回 1 点所需的游戏毫秒（60 秒）。
pub const REGEN_INTERVAL_MS: u64 = 60_000;
/// 锋利：攻击加成。
pub const KEEN_ATTACK_BONUS: u32 = 2;

/// 坚韧的计数器：每 4 次耗耐久只扣 3 次。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ToughCounter {
    uses: u32,
}

impl ToughCounter {
    /// 记一次耗耐久，返回这一次实际扣的点数（1 或 0）。没有坚韧特性时恒为 1，不计数。
    pub fn spend(&mut self, traits: &[Trait]) -> u32 {
        if !traits.contains(&Trait::Tough) {
            return 1;
        }
        self.uses += 1;
        if self.uses % TOUGH_FREE_EVERY == 0 {
            0
        } else {
            1
        }
    }

    /// 连记 `n` 次耗耐久，返回实际扣的总点数；等于逐次调用 [`ToughCounter::spend`] 的和。
    pub fn spend_n(&mut self, traits: &[Trait], n: u32) -> u32 {
        if !traits.contains(&Trait::Tough) {
            return n;
        }
        let before = self.uses;
        self.uses = self.uses.wrapping_add(n);
        let free = self.uses / TOUGH_FREE_EVERY - before / TOUGH_FREE_EVERY;
        n - free
    }

    /// 已累计的耗耐久次数，存档用。
    pub fn uses(&self) -> u32 {
        self.uses
    }

    /// 由存档的累计次数还原。
    pub fn from_uses(uses: u32) -> Self {
        Self { uses }
    }
}

/// 轻巧：效率 +1。
pub fn efficiency_with(base: u32, traits: &[Trait]) -> u32 {
    if traits.contains(&Trait::Light) {
        base + LIGHT_EFFICIENCY_BONUS
    } else {
        base
    }
}

/// 锋利：攻击 +2。
pub fn attack_with(base: u32, traits: &[Trait]) -> u32 {
    if traits.contains(&Trait::Keen) {
        base + KEEN_ATTACK_BONUS
    } else {
        base
    }
}

/// 导热：矿石直接掉落熔炼产物；没有熔炼产物（`smelted` 为 `None`）或没有该特性时掉落原矿。
pub fn ore_drop<'a>(traits: &[Trait], ore: &'a str, smelted: Option<&'a str>) -> &'a str {
    match smelted {
        Some(s) if traits.contains(&Trait::Conductive) => s,
        _ => ore,
    }
}

/// 自愈的计时：累计游戏毫秒，每满 60 秒回 1 点磨损。分多次推进与一次推进结果相同。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RegenClock {
    acc_ms: u64,
}

impl RegenClock {
    /// 当前累计的毫秒（不足 60 秒的零头），存档用。
    pub fn acc_ms(&self) -> u64 {
        self.acc_ms
    }

    /// 由存档的累计毫秒还原。
    pub fn from_acc_ms(acc_ms: u64) -> Self {
        Self { acc_ms }
    }

    /// 推进 `dt_ms` 毫秒，返回实际减少的磨损（不会减到负数，已满时不积攒）。
    pub fn advance(&mut self, traits: &[Trait], dt_ms: u64, wear: &mut u32) -> u32 {
        if !traits.contains(&Trait::Regen) {
            return 0;
        }
        self.acc_ms += dt_ms;
        let ticks = (self.acc_ms / REGEN_INTERVAL_MS) as u32;
        self.acc_ms %= REGEN_INTERVAL_MS;
        let healed = ticks.min(*wear);
        *wear -= healed;
        if *wear == 0 {
            self.acc_ms = 0;
        }
        healed
    }
}
