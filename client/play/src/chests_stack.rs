//! 箱子内容的放入、取出与查看。

use crate::chests::{Chest, ChestStack};

impl Chest {
    /// 优先补齐同种未满格，再填空格；返回实际放入的件数。
    pub fn give(&mut self, stack: ChestStack) -> u32 {
        if let Some(taken) = self.give_large(&stack) {
            return taken;
        }
        let mut left = stack.count;
        let (cap, items) = (self.cap, self.items.clone());
        let limit = |item| cap.unwrap_or_else(|| items.max_stack(item));
        for s in self.slots.iter_mut().flatten() {
            if s.same_kind(&stack) && left > 0 {
                let n = left.min(limit(s.item).saturating_sub(s.count));
                s.count += n;
                left -= n;
            }
        }
        // 抽屉柜一种物品只占一格：已有同种或刚开了一格就不再开新格。
        let held = cap.is_some() && self.slots.iter().flatten().any(|s| s.same_kind(&stack));
        let empty = self.slots.iter_mut().filter(|s| s.is_none() && !held);
        for slot in empty.take(if cap.is_some() { 1 } else { usize::MAX }) {
            if left == 0 {
                break;
            }
            let n = left.min(limit(stack.item));
            *slot = Some(stack.with_count(n));
            left -= n;
        }
        stack.count - left
    }

    /// 从第一个满足 `filter` 的无数据槽位取出至多 `max` 件。
    pub fn take(&mut self, max: u32, filter: &dyn Fn(u32) -> bool) -> Option<ChestStack> {
        if let Some(large) = self.take_large(max, filter) {
            return Some(large);
        }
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
        if let Some((large, n)) = self.large_view(filter) {
            return Some(ChestStack::new(large, n));
        }
        self.slots
            .iter()
            .flatten()
            .find(|s| s.data.is_none() && filter(s.item.0))
            .copied()
    }
}
