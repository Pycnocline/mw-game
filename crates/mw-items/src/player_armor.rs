//! 玩家护甲槽：四格固定对应 头盔、胸甲、护腿、靴子，每格一件。
//! 这里只管穿脱、属性汇总与耐久磨损。

use crate::armor::{ArmorStats, ARMOR_KINDS, ARMOR_SLOTS};
use crate::{ItemId, ItemRegistry, ItemStack, PlayerInv};

impl PlayerInv {
    /// 第 `slot` 格收不收这件物品：必须为对应部位的护甲。
    pub fn armor_allows(&self, reg: &ItemRegistry, slot: usize, item: ItemId) -> bool {
        reg.get(item)
            .armor
            .is_some_and(|spec| ARMOR_KINDS.get(slot) == Some(&spec.slot))
    }

    /// 汇总当前身上已穿戴护甲的防御属性（忽略槽位不符的异常数据）。
    pub fn armor_stats(&self, reg: &ItemRegistry) -> ArmorStats {
        let mut stats = ArmorStats::default();
        for (slot, stack) in self.armor.slots().iter().enumerate() {
            let Some(s) = stack else { continue };
            if let Some(spec) = reg.get(s.item).armor {
                if ARMOR_KINDS.get(slot) == Some(&spec.slot) {
                    stats.add(spec);
                }
            }
        }
        stats
    }

    /// 点一下护甲槽：空手取下；手里是部位匹配的护甲则穿上一件，原有那件换到手里。
    /// 手里不止一件且槽位已占时不动。
    pub fn click_armor(&mut self, reg: &ItemRegistry, slot: usize) {
        if slot >= ARMOR_SLOTS {
            return;
        }
        let worn = self.armor.get(slot);
        match self.cursor.0 {
            None => {
                self.armor.set(slot, None);
                self.cursor.0 = worn;
            }
            Some(c) if self.armor_allows(reg, slot, c.item) => {
                if worn.is_none() {
                    self.armor.set(slot, Some(c.with_count(1)));
                    self.cursor.0 = (c.count > 1).then(|| c.with_count(c.count - 1));
                } else if c.count == 1 {
                    self.armor.set(slot, Some(c));
                    self.cursor.0 = worn;
                }
            }
            Some(_) => {}
        }
    }

    /// 快速卸下护甲放回主背包，背包满就留在身上。
    pub fn unequip_armor(&mut self, reg: &ItemRegistry, slot: usize) {
        if let Some(s) = self.armor.get(slot) {
            let rest: Option<ItemStack> = self.inv.insert(reg, s);
            self.armor.set(slot, rest);
        }
    }

    /// 快速穿戴主背包第 `index` 格的护甲；若对应槽位已有护甲则直接互换。
    /// 不是护甲则返回 `false`。
    pub fn wear_armor(&mut self, reg: &ItemRegistry, index: usize) -> bool {
        let Some(s) = self.inv.get(index) else {
            return false;
        };
        let Some(spec) = reg.get(s.item).armor else {
            return false;
        };
        let Some(slot) = ARMOR_KINDS.iter().position(|&k| k == spec.slot) else {
            return false;
        };
        if s.count != 1 {
            return false;
        }
        let old = self.armor.get(slot);
        self.armor.set(slot, Some(s));
        self.inv.set(index, old);
        true
    }

    /// 对所有在身护甲扣除一次受击耐久 `(raw_damage / 4).max(1)`，损坏则移除。
    /// 返回本次损毁移除的护甲件数。
    pub fn damage_worn_armor(&mut self, reg: &ItemRegistry, raw_damage: u32) -> u32 {
        let wear = ArmorStats::durability_wear(raw_damage);
        if wear == 0 {
            return 0;
        }
        let mut broken = 0u32;
        for slot in 0..self.armor.len() {
            let Some(stack) = self.armor.get(slot) else {
                continue;
            };
            if reg.get(stack.item).armor.is_none() {
                continue;
            }
            match reg.damage_armor(stack, wear) {
                Some(next) => self.armor.set(slot, Some(next)),
                None => {
                    self.armor.set(slot, None);
                    broken += 1;
                }
            }
        }
        broken
    }
}
