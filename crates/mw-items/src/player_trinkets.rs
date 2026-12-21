//! 饰品槽：六格固定对应 头、项链、戒指、戒指、腰带、护符，一格一件。
//! 能放什么与效果换算全在 `mw-gear::tools_accessory_slots`，这里只管存放和取放。

use crate::{ItemId, ItemRegistry, ItemStack, PlayerInv};
use mw_gear::tools_accessory_slots::{trinket, Loadout, SlotKind, Trinket};

/// 饰品槽的槽类，下标即格号。
pub const TRINKET_KINDS: [SlotKind; 6] = [
    SlotKind::Head,
    SlotKind::Necklace,
    SlotKind::Ring,
    SlotKind::Ring,
    SlotKind::Belt,
    SlotKind::Charm,
];
/// 饰品槽格数。
pub const TRINKET_SLOTS: usize = TRINKET_KINDS.len();

fn trinket_of(reg: &ItemRegistry, item: ItemId) -> Option<Trinket> {
    let key = reg.get(item).key.as_str();
    let key = key.strip_prefix("base:").unwrap_or(key);
    trinket(&format!("base:{key}"))
}

impl PlayerInv {
    /// 第 `slot` 格收不收这件物品：槽类相符，且别的格没有戴着同一种。
    pub fn trinket_allows(&self, reg: &ItemRegistry, slot: usize, item: ItemId) -> bool {
        let fits = trinket_of(reg, item).is_some_and(|t| TRINKET_KINDS.get(slot) == Some(&t.slot));
        fits && !(0..TRINKET_SLOTS)
            .any(|i| i != slot && self.trinkets.get(i).is_some_and(|s| s.item == item))
    }

    /// 身上饰品组成的饰品栏，效果查询走它。
    pub fn loadout(&self, reg: &ItemRegistry) -> Loadout {
        let mut out = Loadout::default();
        for s in self.trinkets.slots().iter().flatten() {
            if let Some(t) = trinket_of(reg, s.item) {
                // 存档里超出槽数的不会生效。
                let _ = out.equip(t);
            }
        }
        out
    }

    /// 点一下饰品槽：空手取下；手里是收得下的饰品则放一件，原有的那件换到手里。
    /// 手里不止一件且格子已占时不动。
    pub fn click_trinket(&mut self, reg: &ItemRegistry, slot: usize) {
        if slot >= TRINKET_SLOTS {
            return;
        }
        let worn = self.trinkets.get(slot);
        match self.cursor.0 {
            None => {
                self.trinkets.set(slot, None);
                self.cursor.0 = worn;
            }
            Some(c) if self.trinket_allows(reg, slot, c.item) => {
                if worn.is_none() {
                    self.trinkets.set(slot, Some(c.with_count(1)));
                    self.cursor.0 = (c.count > 1).then(|| c.with_count(c.count - 1));
                } else if c.count == 1 {
                    self.trinkets.set(slot, Some(c));
                    self.cursor.0 = worn;
                }
            }
            Some(_) => {}
        }
    }

    /// 快速卸下：放回主背包，背包满就留在身上。
    pub fn unequip_trinket(&mut self, reg: &ItemRegistry, slot: usize) {
        if let Some(s) = self.trinkets.get(slot) {
            let rest: Option<ItemStack> = self.inv.insert(reg, s);
            self.trinkets.set(slot, rest);
        }
    }

    /// 快速戴上主背包第 `index` 格的一件；不是饰品或没有空格返回 `false`。
    pub fn wear_trinket(&mut self, reg: &ItemRegistry, index: usize) -> bool {
        let Some(s) = self.inv.get(index) else {
            return false;
        };
        let Some(slot) = (0..TRINKET_SLOTS)
            .find(|&i| self.trinkets.get(i).is_none() && self.trinket_allows(reg, i, s.item))
        else {
            return false;
        };
        self.trinkets.set(slot, Some(s.with_count(1)));
        self.inv.take_from(index, 1);
        true
    }
}
