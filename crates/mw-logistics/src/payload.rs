//! Chest and tank contents that travel with an item (see `docs/design/tools/item-payload.md`).
//!
//! Domain `chest` serves every chest-like block, warehouses included. It writes
//! one entry per filled slot: the slot, the item key and the count. Items go by
//! key, never by number; a key this game does not know is skipped. An entry that
//! does not fit (a slot the target does not have, more than a slot holds) fails
//! the whole import and leaves the chest as it was.
//!
//! Domain `tank` writes the fluid number and the amount. Fluids have no key table
//! yet, so the number is what is saved; the payload only makes sense inside one
//! save and one content set until fluids get keys.

use crate::store::{Chest, Tank};
use crate::Stack;
use mw_payload::{BlockEntityPayload, ItemKeys, PayloadError, Reader, Writer};

const CHEST_VERSION: u8 = 1;
const TANK_VERSION: u8 = 1;

impl BlockEntityPayload for Chest {
    fn domain(&self) -> &'static str {
        "chest"
    }

    fn version(&self) -> u8 {
        CHEST_VERSION
    }

    fn export(&self, keys: &dyn ItemKeys) -> Option<Vec<u8>> {
        let entries: Vec<(u32, String, u32)> = self
            .slots()
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                let s = s.as_ref()?;
                Some((i as u32, keys.key_of(s.item)?, s.count))
            })
            .collect();
        if entries.is_empty() {
            return None;
        }
        let mut w = Writer::new();
        w.u32(entries.len() as u32);
        for (slot, key, count) in &entries {
            w.u32(*slot).str(key).u32(*count);
        }
        Some(w.finish())
    }

    fn import(
        &mut self,
        version: u8,
        bytes: &[u8],
        keys: &dyn ItemKeys,
    ) -> Result<(), PayloadError> {
        if version != CHEST_VERSION {
            return Err(PayloadError::UnknownVersion(version));
        }
        let mut r = Reader::new(bytes);
        let n = r.u32()?;
        // Fill a copy and swap it in only when every entry fit.
        let mut staged = self.clone();
        for _ in 0..n {
            let (slot, key, count) = (r.u32()?, r.str()?, r.u32()?);
            let Some(item) = keys.id_of(&key) else {
                continue;
            };
            let left = staged.set_slot(slot as usize, Some(Stack { item, count }));
            if left.is_some() {
                return Err(PayloadError::Invalid(format!(
                    "格 {slot} 放不下 {count} 个 {key}"
                )));
            }
        }
        *self = staged;
        Ok(())
    }
}

impl BlockEntityPayload for Tank {
    fn domain(&self) -> &'static str {
        "tank"
    }

    fn version(&self) -> u8 {
        TANK_VERSION
    }

    fn export(&self, _: &dyn ItemKeys) -> Option<Vec<u8>> {
        let (fluid, amount) = self.contents()?;
        let mut w = Writer::new();
        w.u32(fluid).u32(amount);
        Some(w.finish())
    }

    fn import(&mut self, version: u8, bytes: &[u8], _: &dyn ItemKeys) -> Result<(), PayloadError> {
        if version != TANK_VERSION {
            return Err(PayloadError::UnknownVersion(version));
        }
        let mut r = Reader::new(bytes);
        let (fluid, amount) = (r.u32()?, r.u32()?);
        if amount > self.capacity() {
            return Err(PayloadError::Invalid(format!(
                "{amount} 毫升装不进 {} 毫升的储罐",
                self.capacity()
            )));
        }
        self.restore(Some((fluid, amount)));
        Ok(())
    }
}
