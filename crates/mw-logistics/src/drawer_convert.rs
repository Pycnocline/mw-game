//! 换算抽屉的换算算术：单机箱子、服务端容器域和物品管共用。柜里只存小件，大件按 [`RATIO`] 折算。

use crate::store::Chest;
use crate::{ItemId, Stack};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 一个大件等于几个小件。
pub const RATIO: u32 = 9;

/// 柜里已有 `have` 个小件、总量上限 `cap` 时，还能整件收下几个大件（最多 `offered` 个）。
pub fn fit_large(have: u32, cap: u32, offered: u32) -> u32 {
    offered.min(cap.saturating_sub(have) / RATIO)
}

impl Chest {
    /// Makes this a conversion drawer (see [`crate::drawer_convert`]).
    pub fn with_conversion(mut self, pairs: Option<Arc<BTreeMap<ItemId, ItemId>>>) -> Self {
        self.conversion = pairs;
        self
    }

    /// The large kind `filter` asks for and how many the held small units make,
    /// unless the filter already accepts the small kind itself.
    pub(crate) fn large_view(&self, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        let pairs = self.conversion.as_ref()?;
        let held = self.slots.first().copied().flatten()?;
        if filter(held.item) {
            return None;
        }
        let (&large, _) = pairs
            .iter()
            .find(|(l, s)| **s == held.item && filter(**l))?;
        let count = held.count / RATIO;
        (count > 0).then_some(Stack { item: large, count })
    }

    /// Takes up to `max` of `large`, as [`Chest::large_view`] offered it.
    pub(crate) fn take_large(&mut self, large: Stack, max: u32) -> Option<Stack> {
        let count = large.count.min(max);
        let held = self.slots.first_mut()?.as_mut()?;
        held.count -= count * RATIO;
        if held.count == 0 {
            self.slots[0] = None;
        }
        if count > 0 {
            self.mark.touch();
        }
        (count > 0).then_some(Stack {
            item: large.item,
            count,
        })
    }

    /// Takes a large item into a conversion drawer as small units. `None` when
    /// the ordinary path applies.
    pub(crate) fn give_large(&mut self, stack: Stack) -> Option<u32> {
        let small = *self.conversion.as_ref()?.get(&stack.item)?;
        let limit = self.stack_limit;
        let slot = self.slots.first_mut()?;
        let have = match slot {
            None => 0,
            Some(s) if s.item == small => s.count,
            Some(_) => return None,
        };
        let units = fit_large(have, limit, stack.count);
        if units > 0 {
            *slot = Some(Stack {
                item: small,
                count: have + units * RATIO,
            });
            self.mark.touch();
        }
        Some(units)
    }
}
