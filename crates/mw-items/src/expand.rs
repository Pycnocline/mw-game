//! 背包扩容。背带增加主背包格数，增容核提高堆叠上限，背部槽里的收纳包提供额外的格。
//! 部件由物品数据声明，规则只在这里：换一套部件不用改界面。

use serde::Deserialize;

use crate::inventory::Inventory;
use crate::item::{ItemRegistry, ItemStack};
use crate::player::{PlayerInv, HOTBAR, PLAYER_SLOTS};

/// 背带槽数与增容核槽数。
pub const STRAP_SLOTS: usize = 3;
/// 增容核槽数，位于升级槽中背带之后。
pub const CORE_SLOTS: usize = 2;
/// 升级槽总数：背带槽加增容核槽。
pub const UPGRADE_SLOTS: usize = STRAP_SLOTS + CORE_SLOTS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
/// 扩容部件的效果，由物品数据的 expand 字段声明。
pub enum Expand {
    /// 装上后主背包多 `slots` 格。
    Strap {
        /// 额外增加的格数。
        slots: usize,
    },
    /// 装上后堆叠上限乘以 `factor`。多个增容核相乘。
    Core {
        /// 堆叠倍数，多个增容核相乘。
        factor: u32,
    },
    /// 背在背部的收纳包，`slots` 格，不能放进自己或别的包。
    Pack {
        /// 收纳包的格数。
        slots: usize,
    },
}

fn expand_of(reg: &ItemRegistry, s: Option<ItemStack>) -> Option<Expand> {
    reg.get(s?.item).expand
}

impl PlayerInv {
    /// 主背包当前的格数。
    pub fn capacity(&self, reg: &ItemRegistry) -> usize {
        let extra: usize = (0..STRAP_SLOTS)
            .filter_map(|i| match expand_of(reg, self.upgrades.get(i)) {
                Some(Expand::Strap { slots }) => Some(slots),
                _ => None,
            })
            .sum();
        PLAYER_SLOTS + extra
    }

    /// 当前堆叠倍数。
    pub fn stack_factor(&self, reg: &ItemRegistry) -> u32 {
        (STRAP_SLOTS..UPGRADE_SLOTS)
            .filter_map(|i| match expand_of(reg, self.upgrades.get(i)) {
                Some(Expand::Core { factor }) => Some(factor.max(1)),
                _ => None,
            })
            .product()
    }

    /// 收纳包的格数，没有包为 0。
    pub fn pack_slots(&self, reg: &ItemRegistry) -> usize {
        match expand_of(reg, self.back.get(0)) {
            Some(Expand::Pack { slots }) => slots,
            _ => 0,
        }
    }

    /// 玩家能否把物品放进某个升级槽。
    pub fn upgrade_allows(&self, reg: &ItemRegistry, slot: usize, item: crate::ItemId) -> bool {
        matches!(
            (reg.get(item).expand, slot < STRAP_SLOTS),
            (Some(Expand::Strap { .. }), true) | (Some(Expand::Core { .. }), false)
        )
    }

    /// 能否把物品放进背部槽，只有收纳包可以。
    pub fn back_allows(&self, reg: &ItemRegistry, item: crate::ItemId) -> bool {
        matches!(reg.get(item).expand, Some(Expand::Pack { .. }))
    }

    /// 收纳包里不能再放任何扩容部件，杜绝嵌套带来的无限容量。
    pub fn pack_allows(&self, reg: &ItemRegistry, item: crate::ItemId) -> bool {
        reg.get(item).expand.is_none()
    }

    /// 让格数和堆叠倍数跟上当前装的部件。放不下的物品先找背包和收纳包里的空位，
    /// 仍放不下的作为返回值交给调用方丢出。装上背带或增容核不会丢任何东西。
    pub fn sync(&mut self, reg: &ItemRegistry) -> Vec<ItemStack> {
        reg.set_stack_factor(self.stack_factor(reg));
        self.fit(reg)
    }

    /// 只按部件调整格数，不碰全局堆叠倍数。返回值同 [`PlayerInv::sync`]。
    pub fn fit(&mut self, reg: &ItemRegistry) -> Vec<ItemStack> {
        let mut displaced = Vec::new();
        let (cap, pack) = (self.capacity(reg), self.pack_slots(reg));
        resize(&mut self.inv, cap, &mut displaced);
        resize(&mut self.pack, pack, &mut displaced);
        self.selected = self.selected.min(HOTBAR - 1);
        let mut left = Vec::new();
        for s in displaced {
            if let Some(rest) = self.inv.insert_into(reg, s, 0..self.inv.len()) {
                if let Some(rest) = self.pack_insert(reg, rest) {
                    left.push(rest);
                }
            }
        }
        left
    }

    /// Shift 点击背包格里的扩容部件时直接装上一件。装上了返回真，
    /// 之后调用方要 `sync` 或 `fit`。
    pub fn equip(&mut self, reg: &ItemRegistry, index: usize) -> bool {
        let Some(s) = self.inv.get(index) else {
            return false;
        };
        let slots = (0..UPGRADE_SLOTS)
            .filter(|&i| self.upgrade_allows(reg, i, s.item))
            .collect::<Vec<_>>();
        let (inv, slots): (&mut Inventory, Vec<usize>) = if !slots.is_empty() {
            (&mut self.upgrades, slots)
        } else if self.back_allows(reg, s.item) {
            (&mut self.back, vec![0])
        } else {
            return false;
        };
        let Some(&free) = slots.iter().find(|&&i| inv.get(i).is_none()) else {
            return false;
        };
        inv.set(free, Some(s.with_count(1)));
        self.inv
            .set(index, (s.count > 1).then(|| s.with_count(s.count - 1)));
        true
    }

    /// 能否整堆收下，不改动内容。先看主背包再看收纳包。
    pub fn can_take(&self, reg: &ItemRegistry, stack: ItemStack) -> bool {
        let Some(rest) = self.inv.clone().insert(reg, stack) else {
            return true;
        };
        reg.get(rest.item).expand.is_none() && self.pack.can_fit(reg, rest)
    }

    fn pack_insert(&mut self, reg: &ItemRegistry, s: ItemStack) -> Option<ItemStack> {
        if self.pack_allows(reg, s.item) {
            self.pack.insert(reg, s)
        } else {
            Some(s)
        }
    }
}

/// 改变容器大小。缩小时被截掉的物品交给 `displaced`。
fn resize(inv: &mut Inventory, size: usize, displaced: &mut Vec<ItemStack>) {
    if inv.len() == size {
        return;
    }
    let mut next = Inventory::new(size);
    for (i, s) in inv.slots().iter().enumerate() {
        match (*s, i < size) {
            (Some(s), true) => next.set(i, Some(s)),
            (Some(s), false) => displaced.push(s),
            _ => {}
        }
    }
    *inv = next;
}
