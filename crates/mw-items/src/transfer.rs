use std::ops::Range;

use crate::inventory::Inventory;
use crate::item::{ItemRegistry, ItemStack};

/// 鼠标指针上抓着的物品。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cursor(pub Option<ItemStack>);

impl Cursor {
    /// 抓着的物品副本，空手为 None。
    pub fn held(&self) -> Option<ItemStack> {
        self.0
    }
}

/// 左键：空手拿起整堆；有物品则放下、合并，种类不同则交换。
pub fn click_left(reg: &ItemRegistry, slot: &mut Option<ItemStack>, cursor: &mut Cursor) {
    // 旧箱子可能有超上限的栈，每次最多取出一格合法数量。
    if let Some(s) = *slot {
        let cap = reg.max_stack(s.item);
        if s.count > cap {
            if cursor.0.is_none() {
                cursor.0 = Some(s.with_count(cap));
                *slot = Some(s.with_count(s.count - cap));
            }
            return;
        }
    }
    match (cursor.0, *slot) {
        (None, s) => {
            *slot = None;
            cursor.0 = s;
        }
        (Some(c), None) => {
            *slot = Some(c);
            cursor.0 = None;
        }
        (Some(c), Some(s)) if c.same_kind(&s) => {
            let moved = reg.max_stack(s.item).saturating_sub(s.count).min(c.count);
            *slot = Some(s.with_count(s.count + moved));
            cursor.0 = (c.count > moved).then(|| c.with_count(c.count - moved));
        }
        (Some(c), Some(s)) => {
            *slot = Some(c);
            cursor.0 = Some(s);
        }
    }
}

/// 右键：空手拿起一半（向上取整）；有物品则放下一件，种类不同则交换。
pub fn click_right(reg: &ItemRegistry, slot: &mut Option<ItemStack>, cursor: &mut Cursor) {
    match (cursor.0, *slot) {
        (None, Some(s)) => {
            let take = s.count.div_ceil(2).min(reg.max_stack(s.item));
            cursor.0 = Some(s.with_count(take));
            *slot = (s.count > take).then(|| s.with_count(s.count - take));
        }
        (None, None) => {}
        (Some(_), Some(s)) if s.count > reg.max_stack(s.item) => {}
        (Some(c), None) => put_one(slot, cursor, c),
        (Some(c), Some(s)) if c.same_kind(&s) => {
            if s.count < reg.max_stack(s.item) {
                *slot = Some(s.with_count(s.count + 1));
                cursor.0 = (c.count > 1).then(|| c.with_count(c.count - 1));
            }
        }
        (Some(c), Some(s)) => {
            *slot = Some(c);
            cursor.0 = Some(s);
        }
    }
}

fn put_one(slot: &mut Option<ItemStack>, cursor: &mut Cursor, c: ItemStack) {
    *slot = Some(c.with_count(1));
    cursor.0 = (c.count > 1).then(|| c.with_count(c.count - 1));
}

/// 按住拖过若干格：`one_each` 为真时每格放一件（右键拖动），否则平均分配（左键拖动）。
/// 只写入空格或同种且有余量的格，其余格跳过。
pub fn drag(
    reg: &ItemRegistry,
    inv: &mut Inventory,
    cells: &[usize],
    cursor: &mut Cursor,
    one_each: bool,
) {
    let Some(c) = cursor.0 else { return };
    let max = reg.max_stack(c.item);
    let room = |inv: &Inventory, i: usize| match inv.get(i) {
        None => Some(max),
        Some(s) if s.same_kind(&c) && s.count < max => Some(max - s.count),
        _ => None,
    };
    let mut targets: Vec<usize> = Vec::new();
    for &i in cells {
        if i < inv.len() && !targets.contains(&i) && room(inv, i).is_some() {
            targets.push(i);
        }
    }
    if targets.is_empty() {
        return;
    }
    let share = if one_each {
        1
    } else {
        (c.count / targets.len() as u32).max(1)
    };
    let mut left = c.count;
    for i in targets {
        let n = share.min(room(inv, i).unwrap_or(0)).min(left);
        if n == 0 {
            continue;
        }
        let have = inv.get(i).map_or(0, |s| s.count);
        inv.set(i, Some(c.with_count(have + n)));
        left -= n;
    }
    cursor.0 = (left > 0).then(|| c.with_count(left));
}

/// Shift 加左键：把一格整堆移进目标范围，放不下的留在原格。
/// 同一容器内移动时，源格不应在目标范围内。
pub fn quick_move(
    reg: &ItemRegistry,
    from: &mut Inventory,
    index: usize,
    to: &mut Inventory,
    range: Range<usize>,
) {
    let Some(stack) = from.get(index) else { return };
    let rest = to.insert_into(reg, stack, range);
    from.set(index, rest);
}

/// 同一容器内的 Shift 移动，例如主背包与快捷栏之间。
pub fn quick_move_within(
    reg: &ItemRegistry,
    inv: &mut Inventory,
    index: usize,
    range: Range<usize>,
) {
    if range.contains(&index) {
        return;
    }
    let Some(stack) = inv.get(index) else { return };
    let rest = inv.insert_into(reg, stack, range);
    inv.set(index, rest);
}

/// 双击：把光标上的物品凑满，从容器里收集同种物品，先收未满的堆。
pub fn collect_to_cursor(reg: &ItemRegistry, inv: &mut Inventory, cursor: &mut Cursor) {
    let Some(mut c) = cursor.0 else { return };
    let max = reg.max_stack(c.item);
    for full_pass in [false, true] {
        for i in 0..inv.len() {
            let Some(s) = inv.get(i) else { continue };
            if !s.same_kind(&c) || (!full_pass && s.count >= max) {
                continue;
            }
            if let Some(t) = inv.take_from(i, max.saturating_sub(c.count)) {
                c.count += t.count;
            }
        }
    }
    cursor.0 = Some(c);
}
