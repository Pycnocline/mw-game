//! 配对与非空库存独立存档。只写稳定物品键；入口数由配对恢复，开窗许可不落盘。

use super::{Account, Frequencies, FREQ_CHEST_SLOTS};
use mw_items::{Inventory, ItemRegistry, ItemStack};
use mw_runtime::{Reader, Writer};
use mw_save::StateStore;
use std::collections::BTreeSet;

const DOMAIN: &str = "workshop_frequency";

fn account(r: &mut Reader<'_>) -> Result<Account, String> {
    let owner = r.u64()?;
    let code = r.u32()?;
    if !(1..=999).contains(&code) {
        return Err("同频箱频码无效".into());
    }
    Ok((owner, code as u16))
}

impl Frequencies {
    pub(crate) fn save(
        &self,
        store: &mut dyn StateStore,
        items: &ItemRegistry,
    ) -> Result<(), String> {
        let mut w = Writer::new();
        w.u8(1).u32(self.pairs.len() as u32);
        for (&(_, [x, y, z]), &(owner, code)) in &self.pairs {
            w.i32(x).i32(y).i32(z).u64(owner).u32(code.into());
        }
        for (&(owner, code), stock) in &self.stock {
            if stock.slots.slots().iter().all(Option::is_none) {
                continue;
            }
            w.u64(owner).u32(code.into());
            for (slot, item) in stock.slots.slots().iter().enumerate() {
                if let Some(s) = item {
                    w.u8(slot as u8).str(&items.get(s.item).key).u32(s.count);
                }
            }
            w.u8(u8::MAX);
        }
        store
            .write_state(DOMAIN, &w.finish())
            .map_err(|e| e.to_string())
    }

    pub(crate) fn load(
        &mut self,
        store: &mut dyn StateStore,
        items: &ItemRegistry,
    ) -> Result<(), String> {
        let Some(bytes) = store.read_state(DOMAIN).map_err(|e| e.to_string())? else {
            return Ok(());
        };
        let mut r = Reader::new(&bytes);
        if r.u8()? != 1 {
            return Err("不支持的同频箱存档版本".into());
        }
        let mut next = Self {
            block: self.block,
            pairs: Default::default(),
            stock: Default::default(),
            opened: Default::default(),
        };
        for _ in 0..r.u32()? {
            let pos = [r.i32()?, r.i32()?, r.i32()?];
            if next.pairs.contains_key(&super::entry_key(pos)) {
                return Err("同频箱入口重复".into());
            }
            next.pair(pos, account(&mut r)?);
        }
        let mut saved = BTreeSet::new();
        while !r.is_empty() {
            let key = account(&mut r)?;
            if !saved.insert(key) {
                return Err("同频库存重复".into());
            }
            let mut slots = Inventory::new(FREQ_CHEST_SLOTS);
            loop {
                let slot = r.u8()?;
                if slot == u8::MAX {
                    break;
                }
                let slot = usize::from(slot);
                let id = items.id(r.str()?).ok_or("同频库存含未知物品")?;
                let count = r.u32()?;
                if slot >= FREQ_CHEST_SLOTS
                    || slots.get(slot).is_some()
                    || count == 0
                    || count > items.max_stack(id)
                {
                    return Err("同频库存格无效".into());
                }
                slots.set(slot, Some(ItemStack::new(id, count)));
            }
            next.stock.entry(key).or_default().slots = slots;
        }
        *self = next;
        Ok(())
    }
}
