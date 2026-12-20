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
    // 旧版超限栈可能需要多于现有格数的空间，取出余量后才能整理。
    if free
        .iter()
        .filter_map(|&i| inv.get(i))
        .any(|s| s.count > reg.max_stack(s.item))
    {
        return;
    }
    let mut stacks: Vec<ItemStack> = Vec::new();
    for &i in &free {
        if let Some(s) = inv.take_from(i, u32::MAX) {
            match stacks.iter_mut().find(|t| t.same_kind(&s)) {
                Some(t) => t.count += s.count,
                None => stacks.push(s),
            }
        }
    }
    stacks.sort_by(|a, b| {
        let (da, db) = (reg.get(a.item), reg.get(b.item));
        (da.category, &da.key, a.data).cmp(&(db.category, &db.key, b.data))
    });
    let mut cell = free.iter();
    for s in stacks {
        let max = reg.max_stack(s.item);
        let mut left = s.count;
        while left > 0 {
            let Some(&i) = cell.next() else { return };
            let n = left.min(max);
            inv.set(i, Some(s.with_count(n)));
            left -= n;
        }
    }
}
