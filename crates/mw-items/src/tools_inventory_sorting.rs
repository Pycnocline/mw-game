//! 背包整理类界面规则：排序与拖动放置、工作台平均分配与清空、背包内直接使用、
//! 快速存放、槽位锁定与背包搜索。纯逻辑、整数运算，同样输入得到同样结果；
//! 所有“一键”操作都不动已锁槽位（`locked` 为被锁的格下标）。

use std::ops::Range;

use crate::inventory::Inventory;
use crate::item::{ItemId, ItemRegistry, ItemStack};
use crate::sort::sort_range;
use crate::transfer::{drag, Cursor};

/// 快速存放的搜索半径，单位为格；容器与玩家的距离平方不超过其平方才算“附近”。
pub const QUICK_STACK_RADIUS: i32 = 16;

/// 中键排序：整理范围内未锁的格，已锁的格保持原样。
pub fn middle_sort(reg: &ItemRegistry, inv: &mut Inventory, range: Range<usize>, locked: &[usize]) {
    sort_range(reg, inv, range, locked);
}

/// 拖动放置：左键拖动均分（`one_each` 为假），右键拖动逐格放一件；已锁的格不接收。
pub fn drag_place(
    reg: &ItemRegistry,
    inv: &mut Inventory,
    cells: &[usize],
    cursor: &mut Cursor,
    one_each: bool,
    locked: &[usize],
) {
    let open: Vec<usize> = cells
        .iter()
        .copied()
        .filter(|i| !locked.contains(i))
        .collect();
    drag(reg, inv, &open, cursor, one_each);
}

/// Shift 双击：把 `from` 中与 `index` 格同种的全部物品移进 `to` 的范围，
/// 已锁的源格不动，放不下的留在原格。返回实际移走的件数。
pub fn transfer_same_kind(
    reg: &ItemRegistry,
    from: &mut Inventory,
    index: usize,
    to: &mut Inventory,
    range: Range<usize>,
    locked: &[usize],
) -> u32 {
    let Some(kind) = from.get(index) else {
        return 0;
    };
    let mut moved = 0;
    for i in 0..from.len() {
        let Some(s) = from.get(i) else { continue };
        if locked.contains(&i) || !s.same_kind(&kind) {
            continue;
        }
        let rest = to.insert_into(reg, s, range.clone());
        moved += s.count - rest.map_or(0, |r| r.count);
        from.set(i, rest);
    }
    moved
}

/// 工作台“平均分配”：把 `cells` 中已有物品的同种总量尽量均摊到这些格里。
/// 只处理这些格里的第一种物品；多出的余数从靠前的格开始各多放一件，超出堆叠上限的退回返回值。
pub fn spread_evenly(
    reg: &ItemRegistry,
    table: &mut Inventory,
    cells: &[usize],
) -> Option<ItemStack> {
    let kind = cells.iter().find_map(|&i| table.get(i))?;
    let max = reg.max_stack(kind.item);
    let group: Vec<usize> = cells
        .iter()
        .copied()
        .filter(|&i| table.get(i).is_none_or(|s| s.same_kind(&kind)))
        .collect();
    let total: u32 = group
        .iter()
        .filter_map(|&i| table.get(i))
        .map(|s| s.count)
        .sum();
    let n = group.len() as u32;
    let (share, extra) = (total / n, total % n);
    let mut left = total;
    for (k, &i) in group.iter().enumerate() {
        let want = (share + u32::from((k as u32) < extra)).min(max).min(left);
        table.set(i, (want > 0).then(|| kind.with_count(want)));
        left -= want;
    }
    (left > 0).then(|| kind.with_count(left))
}

/// 工作台“清空”：把 `table` 全部退回 `inv`（先补同种堆再占空格），放不下的留在台面；
/// 背包里已锁的格不接收。返回仍留在台面的件数。
pub fn clear_table(
    reg: &ItemRegistry,
    table: &mut Inventory,
    inv: &mut Inventory,
    locked: &[usize],
) -> u32 {
    let mut left = 0;
    for i in 0..table.len() {
        let Some(mut s) = table.get(i) else { continue };
        for j in (0..inv.len()).filter(|j| !locked.contains(j)) {
            let Some(rest) = inv.insert_into(reg, s, j..j + 1) else {
                s.count = 0;
                break;
            };
            s = rest;
        }
        table.set(i, (s.count > 0).then_some(s));
        left += s.count;
    }
    left
}

/// 背包界面里右键可直接打开的面板。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    /// 背包（含各类背包物品自带的格子）。
    Pack,
    /// 地图界面。
    Map,
    /// 指南界面。
    Guide,
}

/// 右键背包内的一格：按调用方给出的 `(物品标识, 面板)` 表决定打开什么，无匹配返回 `None`。
pub fn use_in_inventory(
    reg: &ItemRegistry,
    stack: Option<ItemStack>,
    table: &[(&str, Panel)],
) -> Option<Panel> {
    let key = &reg.get(stack?.item).key;
    table.iter().find(|(k, _)| k == key).map(|&(_, p)| p)
}

/// 一个带位置的附近容器，位置为整数格坐标。
#[derive(Clone, Debug)]
pub struct Nearby {
    /// 容器所在格坐标。
    pub pos: (i32, i32, i32),
    /// 容器内容。
    pub inv: Inventory,
}

/// 快速存放：背包 `range` 内未锁的每格，若某个附近容器（距离不超过 [`QUICK_STACK_RADIUS`]）
/// 已有同种物品，就放进最近的这样的容器（距离相同按列表顺序）；放不下的留在背包。
/// 返回移走的总件数。
pub fn quick_stack(
    reg: &ItemRegistry,
    inv: &mut Inventory,
    range: Range<usize>,
    locked: &[usize],
    origin: (i32, i32, i32),
    nearby: &mut [Nearby],
) -> u32 {
    let d2 = |p: (i32, i32, i32)| {
        let (dx, dy, dz) = (p.0 - origin.0, p.1 - origin.1, p.2 - origin.2);
        i64::from(dx) * i64::from(dx)
            + i64::from(dy) * i64::from(dy)
            + i64::from(dz) * i64::from(dz)
    };
    let limit = i64::from(QUICK_STACK_RADIUS) * i64::from(QUICK_STACK_RADIUS);
    let mut order: Vec<usize> = (0..nearby.len())
        .filter(|&k| d2(nearby[k].pos) <= limit)
        .collect();
    order.sort_by_key(|&k| (d2(nearby[k].pos), k));
    let mut moved = 0;
    for i in range.start..range.end.min(inv.len()) {
        let Some(mut s) = inv.get(i) else { continue };
        if locked.contains(&i) {
            continue;
        }
        for &k in &order {
            let has = nearby[k]
                .inv
                .slots()
                .iter()
                .flatten()
                .any(|t| t.same_kind(&s));
            if !has {
                continue;
            }
            let rest = nearby[k].inv.insert(reg, s);
            moved += s.count - rest.map_or(0, |r| r.count);
            match rest {
                Some(r) => s = r,
                None => {
                    s.count = 0;
                    break;
                }
            }
        }
        inv.set(i, (s.count > 0).then_some(s));
    }
    moved
}

/// 槽位锁定切换：已锁则解锁，未锁则加入并保持升序。越界的格忽略。
pub fn toggle_lock(locked: &mut Vec<usize>, index: usize, slots: usize) {
    if index >= slots {
        return;
    }
    match locked.binary_search(&index) {
        Ok(p) => {
            locked.remove(p);
        }
        Err(p) => locked.insert(p, index),
    }
}

/// 把锁定表写成存档文本（升序 JSON 数组）。
pub fn locks_to_json(locked: &[usize]) -> String {
    let mut v = locked.to_vec();
    v.sort_unstable();
    v.dedup();
    serde_json::to_string(&v).unwrap_or_else(|_| "[]".into())
}

/// 读回锁定表，丢弃越界项；文本损坏返回空表。
pub fn locks_from_json(text: &str, slots: usize) -> Vec<usize> {
    let mut v: Vec<usize> = serde_json::from_str(text).unwrap_or_default();
    v.retain(|&i| i < slots);
    v.sort_unstable();
    v.dedup();
    v
}

/// 背包搜索：物品显示名或标识含 `query`（忽略大小写），或 `tags` 给出的标签之一与 `query`
/// 完全相同时命中，返回命中的格下标。空查询不命中任何格。
pub fn search(
    reg: &ItemRegistry,
    inv: &Inventory,
    query: &str,
    tags: &dyn Fn(ItemId) -> Vec<String>,
) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    (0..inv.len())
        .filter(|&i| {
            inv.get(i).is_some_and(|s| {
                let d = reg.get(s.item);
                d.name.to_lowercase().contains(&q)
                    || d.key.to_lowercase().contains(&q)
                    || tags(s.item).iter().any(|t| t.to_lowercase() == q)
            })
        })
        .collect()
}
