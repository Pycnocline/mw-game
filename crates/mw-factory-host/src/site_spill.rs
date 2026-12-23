//! 站点方块拆掉时掉出来的东西：出货盘里的，加上站点里还没出货的料。

use crate::site_stock::lock;
use crate::SiteHost;
use mw_items::ItemRegistry;
use mw_world::BlockPos;
use std::collections::BTreeMap;

impl SiteHost {
    /// 记下物品名到编号：拆站点时手边没有物品表。
    pub(crate) fn remember_ids(&mut self, items: &ItemRegistry) {
        if self.item_ids.is_empty() {
            self.item_ids = items
                .ids()
                .map(|id| (items.get(id).key.to_string(), id.0))
                .collect();
        }
    }

    /// 拆掉的站点里的东西，交给调用方掉落。
    pub(crate) fn take_spilled(&mut self) -> Vec<mw_machine::Dropped> {
        std::mem::take(&mut self.spilled)
    }

    /// 站点拆除时清掉它的盘，要在站点本身拆掉之前调用。
    pub(crate) fn spill(&mut self, pos: BlockPos) {
        let mut all: BTreeMap<u32, u32> = self
            .trays
            .remove(&pos)
            .map(|shelf| std::mem::take(&mut lock(&shelf).0))
            .unwrap_or_default();
        for w in &self.stocks {
            for (key, n) in (w.held)(self, pos) {
                if let Some(&id) = self.item_ids.get(&key) {
                    *all.entry(id).or_default() += u32::try_from(n).unwrap_or(u32::MAX);
                }
            }
        }
        if !all.is_empty() {
            self.spilled.push(mw_machine::Dropped {
                pos,
                items: all.into_iter().collect(),
                fluids: Vec::new(),
            });
        }
    }
}
