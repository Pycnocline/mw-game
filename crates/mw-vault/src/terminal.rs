//! 终端的视图与动作：搜索、排序、存取、流体单位和“请求制作”按钮是否出现。
//!
//! 这里是无界面的视图模型，绘制由界面层完成。

use crate::access::Perm;
use crate::media::{Medium, Refusal};
use crate::vault::Stock;
use crate::Key;

/// 终端的栏目：物品、流体，或合并显示。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Items,
    Fluids,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Name,
    Count,
    Key,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub medium: Medium,
    pub key: Key,
    pub name: String,
    pub count: u64,
    /// 没有库存但有工艺卡可做。
    pub craftable: bool,
}

#[derive(Clone, Debug)]
pub struct Terminal {
    pub tab: Tab,
    pub search: String,
    pub sort: Sort,
    pub descending: bool,
    pub craftable_only: bool,
}

impl Default for Terminal {
    fn default() -> Self {
        Self {
            tab: Tab::Both,
            search: String::new(),
            sort: Sort::Name,
            descending: false,
            craftable_only: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Denied {
    /// 操作者没有这项权限。
    Permission,
    /// 存不进去，原因照实给。
    Refused(Refusal),
    /// 网络里没有这么多。
    Short { have: u64 },
}

impl Terminal {
    /// 终端上的条目。`name` 给出显示名，`craftable` 给出某资源是否有可用工艺卡。
    pub fn entries(
        &self,
        vault: &impl Stock,
        perm: Perm,
        name: &dyn Fn(Medium, Key) -> String,
        craftable: &dyn Fn(Medium, Key) -> bool,
    ) -> Vec<Entry> {
        if !perm.has(Perm::VIEW) {
            return Vec::new();
        }
        let media: &[Medium] = match self.tab {
            Tab::Items => &[Medium::Item],
            Tab::Fluids => &[Medium::Fluid],
            Tab::Both => &[Medium::Item, Medium::Fluid],
        };
        let needle = self.search.to_lowercase();
        let mut out: Vec<Entry> = Vec::new();
        for &m in media {
            let stored = vault.listing(m);
            for (&key, &count) in &stored {
                out.push(Entry {
                    medium: m,
                    key,
                    name: name(m, key),
                    count,
                    craftable: craftable(m, key),
                });
            }
        }
        out.retain(|e| needle.is_empty() || e.name.to_lowercase().contains(&needle));
        if self.craftable_only {
            out.retain(|e| e.craftable);
        }
        match self.sort {
            Sort::Name => out.sort_by(|a, b| a.name.cmp(&b.name).then(a.key.cmp(&b.key))),
            Sort::Count => out.sort_by(|a, b| a.count.cmp(&b.count).then(a.key.cmp(&b.key))),
            Sort::Key => out.sort_by_key(|e| (e.medium, e.key)),
        }
        if self.descending {
            out.reverse();
        }
        out
    }

    /// 没有制作处理器时终端只能存取，不显示“请求制作”。需要制作权限。
    pub fn craft_button(&self, perm: Perm, has_processor: bool) -> bool {
        has_processor && perm.has(Perm::CRAFT)
    }

    /// 从手上存入网络。装不下的数量不动，由调用方留在手上。返回存入量。
    pub fn put(
        &self,
        vault: &mut impl Stock,
        perm: Perm,
        medium: Medium,
        key: Key,
        n: u64,
    ) -> Result<u64, Denied> {
        if !perm.has(Perm::INSERT) {
            return Err(Denied::Permission);
        }
        let dep = vault.insert(medium, key, n);
        match (dep.stored, dep.reason) {
            (0, Some(r)) if n > 0 => Err(Denied::Refused(r)),
            _ => Ok(dep.stored),
        }
    }

    /// 取出至多 `n`，不超过 `limit`（一堆的上限或便携罐容量）。网络里没有时给出现有数量。
    pub fn take(
        &self,
        vault: &mut impl Stock,
        perm: Perm,
        medium: Medium,
        key: Key,
        n: u64,
        limit: u64,
    ) -> Result<u64, Denied> {
        if !perm.has(Perm::EXTRACT) {
            return Err(Denied::Permission);
        }
        let want = n.min(limit);
        let have = vault.total(medium, key);
        if have == 0 && want > 0 {
            return Err(Denied::Short { have });
        }
        Ok(vault.extract(medium, key, want))
    }
}

/// 便携罐容量：20 份熔融材料，毫升。
pub const CANISTER_ML: u64 = 2_400;

/// 流体数量统一显示为毫升，加千位分隔，不换算成其他单位。
pub fn format_ml(ml: u64) -> String {
    let digits = ml.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{out} 毫升")
}
