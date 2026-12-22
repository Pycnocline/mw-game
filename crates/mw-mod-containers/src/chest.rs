//! 单个箱子：固定格数，按物品表限制单格容量。自客户端箱子实现复制抽出。

use crate::Burn;
use mw_items::{ItemRegistry, ItemStack};
use mw_runtime::action::ResKey;
use std::sync::Arc;

/// 普通箱子的格数。
pub const CHEST_SLOTS: usize = 27;

/// 与背包共用同一种物品栈，附加数据只在本世界的表内比较。
pub type ChestStack = ItemStack;

fn limit_for(cap: Option<u32>, items: &ItemRegistry, item: mw_items::ItemId) -> u32 {
    cap.unwrap_or_else(|| items.max_stack(item))
}

/// 固定格数的箱子。
#[derive(Clone, Debug)]
pub struct Chest {
    pub(crate) slots: Vec<Option<ChestStack>>,
    pub(crate) burn: Option<Burn>,
    /// 每格容量，覆盖物品的堆叠上限（抽屉柜）；`None` 按物品堆叠上限。
    slot_cap: Option<u32>,
    /// 换算抽屉。
    converting: bool,
    items: Arc<ItemRegistry>,
}

impl Chest {
    /// 创建空箱，和使用它的背包共享物品及数据登记表。
    pub fn new(slots: usize, items: Arc<ItemRegistry>) -> Self {
        Self {
            slots: vec![None; slots],
            burn: None,
            slot_cap: None,
            converting: false,
            items,
        }
    }

    /// 以现成的槽位内容构造，不按单格上限截断（旧存档允许超限）。
    /// 宿主把自己的箱子装进域状态时用。
    pub fn from_slots(slots: Vec<Option<ChestStack>>, items: Arc<ItemRegistry>) -> Self {
        Self {
            slots,
            burn: None,
            slot_cap: None,
            converting: false,
            items,
        }
    }

    /// 以现成的槽位与燃烧状态构造熔炉，槽位按 [`crate::FURNACE_SLOTS`] 排列。
    pub fn furnace(slots: Vec<Option<ChestStack>>, burn: Burn, items: Arc<ItemRegistry>) -> Self {
        Self {
            slots,
            burn: Some(burn),
            slot_cap: None,
            converting: false,
            items,
        }
    }

    /// 设定每格容量，抽屉柜用。容量超过物品堆叠上限时，一格就是一大堆同种物品。
    pub fn with_slot_cap(mut self, cap: Option<u32>) -> Self {
        self.slot_cap = cap.filter(|c| *c > 0);
        self
    }

    /// 存档与差量里的容量字：低位是每格容量（0 为没有），最高位标记换算抽屉。
    pub fn with_cap_word(mut self, word: u32) -> Self {
        self.converting = word & crate::CONVERT_FLAG != 0;
        self.with_slot_cap(Some(word & !crate::CONVERT_FLAG))
    }

    /// 与 [`Chest::with_cap_word`] 相反。
    pub fn cap_word(&self) -> u32 {
        let flag = if self.converting {
            crate::CONVERT_FLAG
        } else {
            0
        };
        self.slot_cap.unwrap_or(0) | flag
    }

    /// 是否换算抽屉。
    pub fn converting(&self) -> bool {
        self.converting
    }

    /// 每格容量覆盖值，普通箱子为 `None`。
    pub fn slot_cap(&self) -> Option<u32> {
        self.slot_cap
    }

    fn limit_of(&self, item: mw_items::ItemId) -> u32 {
        limit_for(self.slot_cap, &self.items, item)
    }

    /// 是否熔炉：有燃烧状态的容器。
    pub fn is_furnace(&self) -> bool {
        self.burn.is_some()
    }

    /// 熔炉的燃烧状态，箱子为 `None`。
    pub fn burn(&self) -> Option<&Burn> {
        self.burn.as_ref()
    }

    /// 箱内物品总件数。
    pub fn total(&self) -> u32 {
        self.slots
            .iter()
            .flatten()
            .fold(0u32, |n, s| n.saturating_add(s.count))
    }

    /// 指定物品编号在箱内的总件数。
    pub fn count_of(&self, item: u32) -> u32 {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.item.0 == item)
            .fold(0u32, |n, s| n.saturating_add(s.count))
    }

    /// 只读查看全部槽位。
    pub fn slots(&self) -> &[Option<ChestStack>] {
        &self.slots
    }

    /// 本箱使用的物品登记表。
    pub fn items(&self) -> &Arc<ItemRegistry> {
        &self.items
    }

    /// 覆盖第 `i` 格，超出单格上限或越界的部分原样返回给调用方。
    pub fn set_slot(&mut self, i: usize, stack: Option<ChestStack>) -> Option<ChestStack> {
        let Some(slot) = self.slots.get_mut(i) else {
            return stack;
        };
        let Some(s) = stack.filter(|s| s.count > 0) else {
            *slot = None;
            return None;
        };
        // 旧版允许超出单品上限，原地减少时不得把未取出的余量截断。
        let limit = match *slot {
            Some(old) if old.same_kind(&s) && s.count <= old.count => old.count,
            _ => limit_for(self.slot_cap, &self.items, s.item),
        };
        let kept = s.count.min(limit);
        *slot = Some(s.with_count(kept));
        (s.count > kept).then(|| s.with_count(s.count - kept))
    }

    /// 箱内还能继续放进多少件无数据的 `item`。
    pub fn space_for(&self, item: u32) -> u32 {
        self.slots
            .iter()
            .map(|s| match s {
                Some(s) if s.data.is_none() && s.item.0 == item => {
                    self.limit_of(s.item).saturating_sub(s.count)
                }
                None => self.limit_of(mw_items::ItemId(item)),
                _ => 0,
            })
            .sum()
    }

    /// 优先补齐同种未满格，再填空格；返回实际放入的件数。
    pub fn give(&mut self, stack: ChestStack) -> u32 {
        let mut left = stack.count;
        let (cap, items) = (self.slot_cap, self.items.clone());
        let items = &items;
        for s in self.slots.iter_mut().flatten() {
            if s.same_kind(&stack) && left > 0 {
                let n = left.min(limit_for(cap, items, s.item).saturating_sub(s.count));
                s.count += n;
                left -= n;
            }
        }
        // 抽屉柜一种物品只占一格：已有同种就不再开新格。
        let held = cap.is_some() && self.slots.iter().flatten().any(|s| s.same_kind(&stack));
        for slot in self.slots.iter_mut().filter(|s| s.is_none() && !held) {
            if left == 0 {
                break;
            }
            let n = left.min(limit_for(cap, items, stack.item));
            *slot = Some(stack.with_count(n));
            left -= n;
            if cap.is_some() {
                break;
            }
        }
        stack.count - left
    }

    /// 从第一个满足 `filter` 的无数据槽位取出至多 `max` 件。
    pub fn take(&mut self, max: u32, filter: &dyn Fn(u32) -> bool) -> Option<ChestStack> {
        let slot = self
            .slots
            .iter_mut()
            .find(|s| s.is_some_and(|s| s.data.is_none() && filter(s.item.0)))?;
        let s = slot.as_mut()?;
        let n = max.min(s.count);
        let out = s.with_count(n);
        s.count -= n;
        if s.count == 0 {
            *slot = None;
        }
        (n > 0).then_some(out)
    }

    /// 查看第一个满足 `filter` 的无数据槽位内容，不改变箱子。
    pub fn peek(&self, filter: &dyn Fn(u32) -> bool) -> Option<ChestStack> {
        self.slots
            .iter()
            .flatten()
            .find(|s| s.data.is_none() && filter(s.item.0))
            .copied()
    }

    /// 物品栈的稳定键：物品名加完整附加数据，不含运行期编号。
    pub fn key_of(&self, stack: &ChestStack) -> ResKey {
        let data = stack
            .data
            .and_then(|d| self.items.try_item_data(d))
            .map(|d| d.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default();
        ResKey::new(self.items.get(stack.item).key.clone(), data)
    }

    /// 全部槽位按稳定键导出，供域核对与暂存差量使用。
    pub fn keyed(&self) -> Vec<crate::Slot> {
        let fold = |s: &Option<ChestStack>| s.as_ref().map(|s| (self.key_of(s), s.count));
        self.slots.iter().map(fold).collect()
    }
}
