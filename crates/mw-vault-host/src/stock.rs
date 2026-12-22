//! 不经终端窗口的现货查询，工程单位取料前用。

use crate::VaultNet;
use mw_items::{ItemId, ItemRegistry};
use mw_vault::media::Medium;
use mw_vault::terminal::{Entry, Sort, Tab, Terminal};
use mw_world::BlockPos;
use std::collections::BTreeMap;

impl VaultNet {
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
