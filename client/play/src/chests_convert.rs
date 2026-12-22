//! 换算抽屉在单机箱子上的操作。换算规则（物品对、比例）与服务端同一套，在 `mw-mod-containers`。
//!
//! 柜里始终存小件；放入大件按比例折算，按大件取出时只出整件。窗口看到两格：小件总量与大件。

use crate::chests::{Chest, ChestStack};
use mw_items::ItemId;
use mw_mod_containers::fit_large;
pub(crate) use mw_mod_containers::{pairs, Pairs, RATIO};

impl Chest {
    /// 换算抽屉里放大件：折成小件存进唯一一格，只收整件；返回收下的大件数。
    /// 不是换算抽屉、不是大件、或柜里装着别的东西时返回 `None`。
    pub(crate) fn give_large(&mut self, stack: &ChestStack) -> Option<u32> {
        let small = *self.convert.as_ref()?.get(&stack.item)?;
        let cap = self.cap?;
        if stack.data.is_some() {
            return None;
        }
        let slot = self.slots.first_mut()?;
        let have = match slot {
            None => 0,
            Some(s) if s.item == small && s.data.is_none() => s.count,
            // 柜里装着别的（也可能正是大件本身）：按普通抽屉处理。
            Some(_) => return None,
        };
        let units = fit_large(have, cap, stack.count);
        if units > 0 {
            *slot = Some(ChestStack::new(small, have + units * RATIO));
        }
        Some(units)
    }

    /// 过滤条件只认大件时按整件换出：返回大件与件数，并扣掉对应的小件。
    pub(crate) fn take_large(
        &mut self,
        max: u32,
        filter: &dyn Fn(u32) -> bool,
    ) -> Option<ChestStack> {
        let (large, n) = self.large_view(filter)?;
        let n = n.min(max);
        let slot = self.slots.first_mut()?;
        let s = slot.as_mut()?;
        s.count -= n * RATIO;
        if s.count == 0 {
            *slot = None;
        }
        (n > 0).then(|| ChestStack::new(large, n))
    }

    /// 当前存量能换出的大件与件数；过滤条件直接认小件时不换。
    pub(crate) fn large_view(&self, filter: &dyn Fn(u32) -> bool) -> Option<(ItemId, u32)> {
        let pairs = self.convert.as_ref()?;
        let s = self.slots.first()?.as_ref()?;
        if s.data.is_some() || filter(s.item.0) {
            return None;
        }
        let (&large, _) = pairs.iter().find(|(l, sm)| **sm == s.item && filter(l.0))?;
        let n = s.count / RATIO;
        (n > 0).then_some((large, n))
    }

    /// 手动放进来的大件折回小件（装得下才折）。
    pub(crate) fn settle_large(&mut self) {
        let Some(held) = self.slots.first().copied().flatten() else {
            return;
        };
        let small = self.convert.as_ref().and_then(|p| p.get(&held.item));
        let (Some(&small), Some(cap), None) = (small, self.cap, held.data) else {
            return;
        };
        if held.count.checked_mul(RATIO).is_some_and(|n| n <= cap) {
            self.slots[0] = Some(ChestStack::new(small, held.count * RATIO));
        }
    }

    /// 是否换算抽屉。
    pub fn converting(&self) -> bool {
        self.convert.is_some()
    }

    /// 窗口显示的格子：换算抽屉是小件总量与能整件换出的大件两格，其余箱子就是实际格子。
    pub fn window_slots(&self) -> Vec<Option<ChestStack>> {
        if !self.converting() {
            return self.slots.clone();
        }
        let small = self.slots.first().copied().flatten();
        let large = self
            .large_view(&|id| self.pairs_large(ItemId(id)))
            .map(|(item, n)| ChestStack::new(item, n));
        vec![small, large]
    }

    fn pairs_large(&self, item: ItemId) -> bool {
        self.convert.as_ref().is_some_and(|p| p.contains_key(&item))
    }

    /// 换算抽屉的大件格收不收这种物品。
    pub fn accepts_large(&self, item: ItemId) -> bool {
        let small = self.convert.as_ref().and_then(|p| p.get(&item));
        small.is_some_and(|&small| {
            self.slots
                .first()
                .copied()
                .flatten()
                .is_none_or(|s| s.item == small && s.data.is_none())
        })
    }

    /// 把窗口里改过的格子写回；放不下或换算不了的部分原样返回。
    pub fn set_window_slots(&mut self, view: &[Option<ChestStack>]) -> Vec<ChestStack> {
        let mut refund = Vec::new();
        if !self.converting() {
            for (i, &stack) in view.iter().enumerate() {
                refund.extend(self.set_slot(i, stack));
            }
            return refund;
        }
        let before = self.window_slots();
        let count = |s: Option<ChestStack>| s.map_or(0, |s| s.count);
        if view[0] != before[0] {
            refund.extend(self.set_slot(0, view[0]));
            self.settle_large();
        }
        let (old, new) = (before[1], view[1]);
        if old == new {
            return refund;
        }
        // 大件格先扣掉拿走的，再收新放进来的。
        if let Some(old) = old {
            let same = new.is_some_and(|n| n.same_kind(&old));
            let gone = old.count - if same { count(new).min(old.count) } else { 0 };
            if let Some(s) = self.slots.first_mut().and_then(Option::as_mut) {
                s.count = s.count.saturating_sub(gone * RATIO);
                if s.count == 0 {
                    self.slots[0] = None;
                }
            }
        }
        if let Some(new) = new {
            let had = old.filter(|o| o.same_kind(&new)).map_or(0, |o| o.count);
            let added = new.with_count(new.count.saturating_sub(had));
            if added.count > 0 {
                let taken = if self.accepts_large(added.item) {
                    self.give_large(&added).unwrap_or(0)
                } else {
                    0
                };
                if taken < added.count {
                    refund.push(added.with_count(added.count - taken));
                }
            }
        }
        refund
    }
}
