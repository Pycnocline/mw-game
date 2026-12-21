//! 整件护甲：组装、磨损与修复、改装槽，以及改装件与整套加成的效果。

use super::{
    ArmorError, ArmorMod, ArmorSlot, Fastener, Lining, PlateMaterial, FIREPROOF_COOLDOWN_MS,
    MOD_SLOTS, SET_BONUS_WEAR_REDUCTION_PERCENT,
};

/// 一件组装好的护甲。耐久上限取衬里的耐久值（暂定），损坏后保留，修复后可用。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArmorPiece {
    /// 部位。
    pub slot: ArmorSlot,
    /// 甲片材料。
    pub plate: PlateMaterial,
    /// 衬里。
    pub lining: Lining,
    /// 扣件。
    pub fastener: Fastener,
    /// 已装的改装件，至多 [`MOD_SLOTS`] 个。
    pub mods: Vec<ArmorMod>,
    /// 累计磨损。
    pub wear: u32,
}

impl ArmorPiece {
    /// 组装：`plates` 是投入的甲片份数，不足该部位用量则失败。多给的份数不在这里处理。
    pub fn assemble(
        slot: ArmorSlot,
        plate: PlateMaterial,
        lining: Lining,
        fastener: Fastener,
        plates: u32,
    ) -> Result<ArmorPiece, ArmorError> {
        let need = slot.plate_count();
        if plates < need {
            return Err(ArmorError::NotEnoughPlates { need, have: plates });
        }
        Ok(ArmorPiece {
            slot,
            plate,
            lining,
            fastener,
            mods: Vec::new(),
            wear: 0,
        })
    }

    /// 耐久上限，等于衬里决定的耐久。
    pub fn max_durability(&self) -> u32 {
        self.lining.durability()
    }

    /// 剩余耐久。
    pub fn remaining(&self) -> u32 {
        self.max_durability().saturating_sub(self.wear)
    }

    /// 耐久归零即损坏；损坏的护甲仍在，不再提供改装效果由接线方决定。
    pub fn is_broken(&self) -> bool {
        self.remaining() == 0
    }

    /// 承受磨损，上限为耐久上限，返回实际增加的磨损。
    pub fn take_wear(&mut self, amount: u32) -> u32 {
        let add = amount.min(self.remaining());
        self.wear += add;
        add
    }

    /// 修复：恢复至多 `amount` 点，返回实际恢复量；修复后即可再用。
    pub fn repair(&mut self, amount: u32) -> u32 {
        let r = amount.min(self.wear);
        self.wear -= r;
        r
    }

    /// 装一个改装件：槽满或部位不符则失败，失败时不变。
    pub fn install(&mut self, m: ArmorMod) -> Result<(), ArmorError> {
        if m.only_slot().is_some_and(|s| s != self.slot) {
            return Err(ArmorError::WrongSlot);
        }
        if self.mods.len() >= MOD_SLOTS {
            return Err(ArmorError::ModSlotsFull);
        }
        self.mods.push(m);
        Ok(())
    }

    /// 是否装有某改装件。
    pub fn has(&self, m: ArmorMod) -> bool {
        self.mods.contains(&m)
    }
}

/// 一组护甲上的坠落伤害：有缓降改装件减半（向下取整），助跳不影响坠落。
pub fn fall_damage(base: u32, worn: &[ArmorPiece]) -> u32 {
    if worn.iter().any(|p| p.has(ArmorMod::Featherfall)) {
        base / 2
    } else {
        base
    }
}

/// 防火改装件的冷却记账。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Fireproof {
    ready_at_ms: u64,
}

impl Fireproof {
    /// 冷却结束的游戏毫秒（存档用）。
    pub fn ready_at_ms(&self) -> u64 {
        self.ready_at_ms
    }

    /// 由存档里的冷却结束毫秒恢复。
    pub fn from_ready_at_ms(ready_at_ms: u64) -> Self {
        Self { ready_at_ms }
    }

    /// 熔岩接触时调用：冷却已过则免疫这一次并开始 5 秒冷却，返回 `true`；冷却中返回 `false`。
    pub fn absorb(&mut self, now_ms: u64) -> bool {
        if now_ms < self.ready_at_ms {
            return false;
        }
        self.ready_at_ms = now_ms + FIREPROOF_COOLDOWN_MS;
        true
    }
}

/// 整套加成是否生效：4 个部位各一件、档位相同。
pub fn set_bonus_active(worn: &[ArmorPiece]) -> bool {
    let slots_ok = ArmorSlot::ALL
        .into_iter()
        .all(|s| worn.iter().filter(|p| p.slot == s).count() == 1);
    slots_ok && worn.len() == 4 && worn.iter().all(|p| p.plate.tier() == worn[0].plate.tier())
}

/// 应用整套加成后的磨损：生效时降低 20%（向上取整，避免小磨损变零）。
pub fn wear_with_set_bonus(raw: u32, worn: &[ArmorPiece]) -> u32 {
    if set_bonus_active(worn) {
        (raw * (100 - SET_BONUS_WEAR_REDUCTION_PERCENT)).div_ceil(100)
    } else {
        raw
    }
}
