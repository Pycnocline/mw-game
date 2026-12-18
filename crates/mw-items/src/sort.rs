use std::ops::Range;

use crate::inventory::Inventory;
use crate::item::{ItemRegistry, ItemStack};

/// 整理指定范围：合并同种、按类别和标识排序，空格落在末尾。
/// `locked` 里的格保持原样，不参与排序。
pub fn sort_range(reg: &ItemRegistry, inv: &mut Inventory, range: Range<usize>, locked: &[usize]) {
    let end = range.end.min(inv.len());
    let free: Vec<usize> = (range.start.min(end)..end)
        .filter(|i| !locked.contains(i))
        .collect();
    let mut stacks: Vec<ItemStack> = Vec::new();
    for &i in &free {
        if let Some(s) = inv.take_from(i, u32::MAX) {
            match stacks.iter_mut().find(|t| t.item == s.item) {
                Some(t) => t.count += s.count,
                None => stacks.push(s),
            }
        }
    }
    stacks.sort_by(|a, b| {
        let (da, db) = (reg.get(a.item), reg.get(b.item));
        (da.category, &da.key).cmp(&(db.category, &db.key))
    });
    let mut cell = free.iter();
    for s in stacks {
        let max = reg.max_stack(s.item);
        let mut left = s.count;
        while left > 0 {
            let Some(&i) = cell.next() else { return };
            let n = left.min(max);
            inv.set(i, Some(ItemStack::new(s.item, n)));
            left -= n;
        }
    }
}
