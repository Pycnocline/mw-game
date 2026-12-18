use std::ops::Range;

use crate::item::{ItemId, ItemRegistry, ItemStack};

/// 固定格数的物品容器。背包、箱子、机器槽位都用它。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inventory {
    slots: Vec<Option<ItemStack>>,
}

impl Inventory {
    pub fn new(size: usize) -> Self {
        Self {
            slots: vec![None; size],
        }
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn get(&self, i: usize) -> Option<ItemStack> {
        self.slots.get(i).copied().flatten()
    }

    pub fn slots(&self) -> &[Option<ItemStack>] {
        &self.slots
    }

    pub fn slot_mut(&mut self, i: usize) -> &mut Option<ItemStack> {
        &mut self.slots[i]
    }

    pub fn set(&mut self, i: usize, stack: Option<ItemStack>) {
        self.slots[i] = stack.filter(|s| s.count > 0);
    }

    /// 放入物品，先补满同种堆再占空格。返回放不下的部分。
    pub fn insert(&mut self, reg: &ItemRegistry, stack: ItemStack) -> Option<ItemStack> {
        self.insert_into(reg, stack, 0..self.slots.len())
    }

    /// 只在指定格范围内放入。
    pub fn insert_into(
        &mut self,
        reg: &ItemRegistry,
        mut stack: ItemStack,
        range: Range<usize>,
    ) -> Option<ItemStack> {
        let max = reg.max_stack(stack.item);
        let end = range.end.min(self.slots.len());
        let range = range.start.min(end)..end;
        for i in range.clone() {
            if stack.count == 0 {
                break;
            }
            if let Some(s) = &mut self.slots[i] {
                if s.item == stack.item && s.count < max {
                    let moved = (max - s.count).min(stack.count);
                    s.count += moved;
                    stack.count -= moved;
                }
            }
        }
        for i in range {
            if stack.count == 0 {
                break;
            }
            if self.slots[i].is_none() {
                let moved = max.min(stack.count);
                self.slots[i] = Some(ItemStack::new(stack.item, moved));
                stack.count -= moved;
            }
        }
        (stack.count > 0).then_some(stack)
    }

    /// 能否整堆放下，不改动内容。
    pub fn can_fit(&self, reg: &ItemRegistry, stack: ItemStack) -> bool {
        self.clone().insert(reg, stack).is_none()
    }

    pub fn count(&self, item: ItemId) -> u32 {
        self.slots
            .iter()
            .flatten()
            .filter(|s| s.item == item)
            .map(|s| s.count)
            .sum()
    }

    /// 从格中取出至多 n 件。
    pub fn take_from(&mut self, i: usize, n: u32) -> Option<ItemStack> {
        let s = self.slots[i].as_mut()?;
        let moved = n.min(s.count);
        s.count -= moved;
        let item = s.item;
        if s.count == 0 {
            self.slots[i] = None;
        }
        (moved > 0).then(|| ItemStack::new(item, moved))
    }

    /// 凑够才扣除，不够则不改动。从后往前扣，先用掉靠后的堆。
    pub fn remove(&mut self, item: ItemId, mut n: u32) -> bool {
        if self.count(item) < n {
            return false;
        }
        for i in (0..self.slots.len()).rev() {
            if n == 0 {
                break;
            }
            if self.slots[i].is_some_and(|s| s.item == item) {
                n -= self.take_from(i, n).map_or(0, |s| s.count);
            }
        }
        true
    }
}
