//! 不经终端窗口的现货查询，工程单位取料前用。

use crate::VaultNet;
use mw_items::{ItemId, ItemRegistry};
use mw_vault::media::Medium;
use mw_vault::terminal::{Entry, Sort, Tab, Terminal};
use mw_vault_site::SLOTS;
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 终端所在网络里物品盘的占用。一张没有时全为 0。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DiskUse {
    /// 盘架里的物品盘张数。
    pub disks: u32,
    /// 盘里已存件数。
    pub used: u64,
    /// 盘的总容量，件。
    pub cap: u64,
    /// 已占的种类格，同一种物品占两张盘算两格。
    pub kinds: u32,
    /// 种类格总数。
    pub kinds_cap: u32,
}

impl VaultNet {
    /// 终端所在网络里物品盘的占用。终端不在网络上时全为 0。
    pub fn disk_use(&self, term: BlockPos) -> DiskUse {
        let mut out = DiskUse::default();
        let Some(racks) = self.site().net_of(term) else {
            return out;
        };
        for &rack in racks.iter() {
            for slot in 0..SLOTS {
                let disk = self.stored().disk(rack, slot);
                let Some(d) = disk.filter(|d| d.medium == Medium::Item) else {
                    continue;
                };
                out.disks += 1;
                out.used = out.used.saturating_add(d.used());
                out.cap = out.cap.saturating_add(d.limits.total);
                out.kinds = out.kinds.saturating_add(d.kinds());
                out.kinds_cap = out.kinds_cap.saturating_add(d.limits.kinds);
            }
        }
        out
    }

    /// 终端所在网络里各物品的现货，按物品登记键；多于 `u32` 上限的按上限报。
    pub fn item_stock(
        &mut self,
        term: BlockPos,
        items: &ItemRegistry,
    ) -> Option<BTreeMap<String, u32>> {
        let all = Terminal {
            tab: Tab::Items,
            search: String::new(),
            sort: Sort::Name,
            descending: false,
            craftable_only: false,
        };
        let entries = self.entries(term, &all, &|_, _| String::new())?;
        let stock = entries.into_iter().filter(|e| e.medium == Medium::Item);
        let row = |e: Entry| {
            let count = u32::try_from(e.count).unwrap_or(u32::MAX);
            (items.get(ItemId(e.key)).key.clone(), count)
        };
        Some(stock.map(row).collect())
    }
}
