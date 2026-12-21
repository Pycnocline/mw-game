//! 装备与随身物件：饰品槽适配提示、解毒戒指、睡袋。

/// 饰品槽适配提示的颜色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotHintColor {
    /// 当前槽位适配。
    Fits,
    /// 当前槽位不适配。
    Misfit,
}

/// 饰品槽适配提示：列出可装入的槽类，并以颜色标明当前槽位是否适配。
pub fn slot_hint<'a>(allowed: &[&'a str], current: &str) -> (Vec<&'a str>, SlotHintColor) {
    let color = if allowed.contains(&current) {
        SlotHintColor::Fits
    } else {
        SlotHintColor::Misfit
    };
    (allowed.to_vec(), color)
}

/// 伤害类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DamageKind {
    /// 毒性状态（毒性变种与毒性词条的持续伤害）。
    Poison,
    /// 其他伤害。
    Other,
}

/// 解毒戒指：免疫毒性状态的伤害，不影响其他伤害。返回实际受到的伤害。
pub fn damage_after_antidote(wearing_antidote_ring: bool, kind: DamageKind, amount: u32) -> u32 {
    if wearing_antidote_ring && kind == DamageKind::Poison {
        0
    } else {
        amount
    }
}

/// 睡袋：手持展开，不改变重生点，醒来自动收回。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bedroll {
    unfolded: bool,
}

impl Bedroll {
    /// 手持展开。
    pub fn unfold(&mut self) {
        self.unfolded = true;
    }

    /// 醒来：自动收回，返回此前是否处于展开状态。
    pub fn wake(&mut self) -> bool {
        std::mem::take(&mut self.unfolded)
    }

    /// 是否展开。
    pub fn unfolded(&self) -> bool {
        self.unfolded
    }

    /// 是否改变重生点：不改变。
    pub fn changes_respawn(&self) -> bool {
        false
    }
}

/// 联机按多数人睡觉计数：睡觉人数严格超过总人数的一半（总人数为 0 时不成立）。
pub fn majority_asleep(sleeping: u32, total: u32) -> bool {
    total > 0 && sleeping * 2 > total
}
