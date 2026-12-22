//! 通用机柜在库网宿主里的接线：跟着世界事件登记方块、拆除时退还部件、给库网算力供数、存档。
//!
//! 插拔和叠放规则在 `mw-rack-site`，数值换算在 `mw-rack`。机柜贴着控制核时，它汇总出的算力和
//! 调度位计入那张网；供能柱方块还没有，机柜暂时一律按满效算。

use std::collections::{BTreeMap, BTreeSet};

use mw_items::{ItemRegistry, ItemStack};
use mw_rack::{Catalog, Slot, Totals};
use mw_rack_site::{CabinetView, Cabinets, Part};
use mw_save::{Reader, StateStore, Writer};
use mw_vault::compute::Supply;
use mw_world::{BlockId, BlockPos, BlockRegistry, WorldEvent};

use crate::VaultNet;

/// 机柜方块名。
pub const CABINET_BLOCK: &str = "base:rack_cabinet";
const DOMAIN: &str = "rack-cabinets";

/// 机柜状态。
pub(crate) struct Racked {
    /// 机柜方块各朝向的编号；方块表里没有机柜时为空。
    ids: BTreeSet<BlockId>,
    catalog: Catalog,
    site: Cabinets,
    /// 拆下来还没进背包的部件物品名。
    dropped: Vec<String>,
}

fn cabinet_ids(blocks: &dyn BlockRegistry) -> BTreeSet<BlockId> {
    let Some(first) = blocks.lookup(CABINET_BLOCK) else {
        return BTreeSet::new();
    };
    (0..blocks.len() as u32)
        .map(BlockId)
        .filter(|&id| id == first || blocks.state(id).is_some_and(|s| s.first == first))
        .collect()
}

impl Racked {
    pub(crate) fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            ids: cabinet_ids(blocks),
            catalog: Catalog::builtin(),
            site: Cabinets::new(),
            dropped: Vec::new(),
        }
    }

    /// 处理方块变化，机柜有增减时返回 `true`。
    pub(crate) fn apply(&mut self, events: &[WorldEvent]) -> bool {
        let mut changed = false;
        for event in events {
            let WorldEvent::BlockChanged { pos, new, .. } = *event else {
                continue;
            };
            if self.ids.contains(&new) {
                changed |= !self.site.contains(pos);
                self.site.place(pos);
            } else if self.site.contains(pos) {
                let parts = self.site.remove(pos);
                self.dropped
                    .extend(parts.iter().filter_map(Part::item_name));
                changed = true;
            }
        }
        changed
    }

    /// 每格机柜所属的柜子和整柜给的算力，供库网按“贴着控制核”归区。
    fn sources(&self) -> BTreeMap<BlockPos, (BlockPos, Supply)> {
        let mut out = BTreeMap::new();
        for pos in self.site.positions() {
            if out.contains_key(&pos) {
                continue;
            }
            let Some(view) = self.site.view(pos) else {
                continue;
            };
            let totals = self.site.totals(&self.catalog, [view.base], |_| true);
            let supply = Supply {
                units: totals.units,
                slots: totals.slots,
            };
            for i in 0..view.height {
                let cell = BlockPos::new(view.base.x, view.base.y + i as i32, view.base.z);
                out.insert(cell, (view.base, supply));
            }
        }
        out
    }
}

impl VaultNet {
    pub(crate) fn sync_cabinets(&mut self) {
        let sources = self.racked.sources();
        self.network.set_sources(sources);
    }

    /// 点开 `pos` 看到的整柜；不是机柜返回 `None`。
    pub fn cabinet(&self, pos: BlockPos) -> Option<CabinetView> {
        self.racked.site.view(pos)
    }

    /// `pos` 所在整柜的汇总值；不是机柜时全为 0。
    pub fn cabinet_totals(&self, pos: BlockPos) -> Totals {
        let racked = &self.racked;
        racked.site.totals(&racked.catalog, [pos], |_| true)
    }

    /// 名为 `item` 的部件现在能否插进整柜第 `slot` 个插槽。
    pub(crate) fn cabinet_fits(&self, pos: BlockPos, slot: usize, item: &str) -> bool {
        Part::from_item(item)
            .is_some_and(|part| self.racked.site.clone().insert(pos, slot, part).is_ok())
    }

    /// 把名为 `item` 的一件部件插进整柜第 `slot` 个插槽。成功返回 `true`，调用方扣掉这件物品。
    pub fn cabinet_insert(&mut self, pos: BlockPos, slot: usize, item: &str) -> bool {
        let Some(part) = Part::from_item(item) else {
            return false;
        };
        let ok = self.racked.site.insert(pos, slot, part).is_ok();
        if ok {
            self.sync_cabinets();
        }
        ok
    }

    /// 拆空整柜第 `slot` 个插槽，返回拆下的部件物品（服务器连同配件）。
    pub fn cabinet_take(
        &mut self,
        pos: BlockPos,
        slot: usize,
        items: &ItemRegistry,
    ) -> Vec<ItemStack> {
        let parts = self.racked.site.take(pos, slot);
        if parts.is_empty() {
            return Vec::new();
        }
        self.sync_cabinets();
        let names = parts.iter().filter_map(Part::item_name);
        names.filter_map(|n| stack_of(items, &n)).collect()
    }

    /// 取走拆机柜退下来的部件物品。
    pub(crate) fn reap_parts(&mut self, items: &ItemRegistry) -> Vec<ItemStack> {
        let names = std::mem::take(&mut self.racked.dropped);
        names.iter().filter_map(|n| stack_of(items, n)).collect()
    }

    /// 背包放不下的机柜部件退回待取。不是机柜部件返回 `false`。
    pub(crate) fn park_part(&mut self, items: &ItemRegistry, stack: ItemStack) -> bool {
        let key = &items.get(stack.item).key;
        if Part::from_item(key).is_none() {
            return false;
        }
        let names = std::iter::repeat_n(key.clone(), stack.count as usize);
        self.racked.dropped.extend(names);
        true
    }

    pub(crate) fn save_cabinets(&self, store: &mut dyn StateStore) -> Result<(), String> {
        let mut w = Writer::new();
        w.u32(1).bytes(&self.racked.site.save());
        w.u32(self.racked.dropped.len() as u32);
        for name in &self.racked.dropped {
            w.bytes(name.as_bytes());
        }
        store
            .write_state(DOMAIN, &w.finish())
            .map_err(|e| e.to_string())
    }

    pub(crate) fn load_cabinets(&mut self, store: &mut dyn StateStore) -> Result<(), String> {
        let Some(bytes) = store.read_state(DOMAIN).map_err(|e| e.to_string())? else {
            return Ok(());
        };
        let mut r = Reader::new(&bytes);
        if r.u32()? != 1 {
            return Err("未知机柜存档版本".into());
        }
        let site = Cabinets::load(r.bytes()?).map_err(|e| e.to_string())?;
        let mut dropped = Vec::new();
        for _ in 0..r.u32()? {
            let name = std::str::from_utf8(r.bytes()?).map_err(|e| e.to_string())?;
            dropped.push(name.to_string());
        }
        if !r.is_empty() {
            return Err("机柜存档含多余数据".into());
        }
        (self.racked.site, self.racked.dropped) = (site, dropped);
        self.sync_cabinets();
        Ok(())
    }
}

/// 插槽里的部件物品名：空槽为空；定制机一项；服务器固定四项（机箱、处理器、内存、软件）。
pub fn slot_items(slot: &Slot) -> Vec<Option<String>> {
    let name = |p: Part| p.item_name();
    match slot {
        Slot::Empty => Vec::new(),
        Slot::Appliance(id) => vec![name(Part::Appliance(id.clone()))],
        Slot::Server {
            cpu,
            memory,
            software,
        } => vec![
            name(Part::Chassis),
            cpu.and_then(|t| name(Part::Cpu(t))),
            memory.and_then(|t| name(Part::Memory(t))),
            software.clone().and_then(|s| name(Part::Software(s))),
        ],
    }
}

fn stack_of(items: &ItemRegistry, name: &str) -> Option<ItemStack> {
    items.id(name).map(|id| ItemStack::new(id, 1))
}
