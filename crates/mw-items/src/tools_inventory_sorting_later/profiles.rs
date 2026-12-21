//! 整理方案：多套排序规则，按容器类型自动选用，也可单独设置某个容器。

use std::collections::BTreeMap;
use std::ops::Range;

use crate::inventory::Inventory;
use crate::item::{ItemRegistry, ItemStack};
use crate::sort::sort_range;

/// 一套排序规则。
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SortRule {
    /// 先按类别、再按物品标识（与默认整理一致）。
    Category,
    /// 只按物品标识。
    Name,
    /// 数量多的在前，数量相同按物品标识。
    CountDesc,
}

/// 整理方案表：容器类型对应的规则，加上单个容器的覆盖；未设置的用 [`SortRule::Category`]。
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SortProfiles {
    by_kind: BTreeMap<String, SortRule>,
    by_container: BTreeMap<u64, SortRule>,
}

impl SortProfiles {
    /// 空方案表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 给一类容器（如 `"chest"`）指定规则。
    pub fn set_kind(&mut self, kind: &str, rule: SortRule) {
        self.by_kind.insert(kind.to_owned(), rule);
    }

    /// 给单个容器（调用方给的编号）指定规则，优先于容器类型。
    pub fn set_container(&mut self, container: u64, rule: SortRule) {
        self.by_container.insert(container, rule);
    }

    /// 去掉单个容器的覆盖，回到按类型选用。
    pub fn clear_container(&mut self, container: u64) {
        self.by_container.remove(&container);
    }

    /// 某容器该用的规则：单个容器的设置，其次类型的设置，最后默认规则。
    pub fn rule_for(&self, kind: &str, container: u64) -> SortRule {
        self.by_container
            .get(&container)
            .or_else(|| self.by_kind.get(kind))
            .copied()
            .unwrap_or(SortRule::Category)
    }

    /// 写成存档文本。
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".into())
    }

    /// 读回存档文本；损坏时返回空方案表。
    pub fn from_json(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }
}

/// 按规则整理范围内未锁的格：合并同种、按规则排序，空格落在末尾。
pub fn sort_with(
    reg: &ItemRegistry,
    inv: &mut Inventory,
    range: Range<usize>,
    locked: &[usize],
    rule: SortRule,
) {
    if rule == SortRule::Category {
        return sort_range(reg, inv, range, locked);
    }
    let end = range.end.min(inv.len());
    let free: Vec<usize> = (range.start.min(end)..end)
        .filter(|i| !locked.contains(i))
        .collect();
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
        let (ka, kb) = (&reg.get(a.item).key, &reg.get(b.item).key);
        match rule {
            SortRule::CountDesc => (b.count, ka, a.data).cmp(&(a.count, kb, b.data)),
            _ => (ka, a.data).cmp(&(kb, b.data)),
        }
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
