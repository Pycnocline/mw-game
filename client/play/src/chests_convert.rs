//! 换算抽屉：同一种东西的小件与大件共用一个总量，按小件计。
//!
//! 互换的物品对只取配方表里可逆的 1:9 压缩配方（9 个小件压 1 个大件，1 个大件拆回 9 个）。
//! 柜里始终存小件；放入大件按 9 倍折算，按大件取出时只出整件。

use crate::chests::{Chest, ChestStack};
use mw_items::{ItemId, RecipeRegistry};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 一个大件等于几个小件。
pub(crate) const RATIO: u32 = 9;

/// 大件到小件的对照。
pub(crate) type Pairs = Arc<BTreeMap<ItemId, ItemId>>;

/// 从配方表里找出全部可逆的 1:9 物品对。
pub(crate) fn pairs(recipes: &RecipeRegistry) -> Pairs {
    let single = |r: &mw_items::Recipe| match r.ingredients()[..] {
        [one] => Some((one.item, one.count)),
        _ => None,
    };
    let mut out = BTreeMap::new();
    for pack in recipes.all() {
        let Some((small, RATIO)) = single(pack) else {
            continue;
        };
        let large = pack.output.item;
        let reversible = pack.output.count == 1
            && recipes.all().iter().any(|r| {
                single(r) == Some((large, 1)) && r.output.item == small && r.output.count == RATIO
            });
        if reversible {
            out.insert(large, small);
        }
    }
    Arc::new(out)
}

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
        let units = stack.count.min(cap.saturating_sub(have) / RATIO);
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
}
