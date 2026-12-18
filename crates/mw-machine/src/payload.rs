//! A machine's contents as an item payload (domain `machine`, version 1).
//!
//! What is carried: the input stock, the unfinished batches' inputs (they go back
//! to the input side, so no material is lost) and the output stock. Items are
//! written by key name only. Fluids, the order, running progress and energy
//! counters stay with the block: a machine picked up and put down starts without
//! an order and with empty tanks.
use crate::machine::Machine;
use mw_payload::{BlockEntityPayload, ItemKeys, PayloadError, Reader, Writer};
use std::collections::BTreeMap;

const VERSION: u8 = 1;

fn write_items(w: &mut Writer, items: &BTreeMap<String, u32>) {
    w.u32(items.len() as u32);
    for (key, n) in items {
        w.str(key).u32(*n);
    }
}

fn read_items(r: &mut Reader<'_>) -> Result<Vec<(String, u32)>, PayloadError> {
    let n = r.u32()?;
    let mut out = Vec::new();
    for _ in 0..n {
        let key = r.str()?;
        out.push((key, r.u32()?));
    }
    Ok(out)
}

impl BlockEntityPayload for Machine {
    fn domain(&self) -> &'static str {
        "machine"
    }

    fn version(&self) -> u8 {
        VERSION
    }

    fn export(&self, keys: &dyn ItemKeys) -> Option<Vec<u8>> {
        let mut input: BTreeMap<String, u32> = BTreeMap::new();
        let stock = self.input.items();
        let unfinished = self.batches.iter().flat_map(|b| b.inputs.iter().copied());
        for (item, n) in stock.into_iter().chain(unfinished) {
            if let Some(key) = keys.key_of(item).filter(|_| n > 0) {
                *input.entry(key).or_default() += n;
            }
        }
        let mut output: BTreeMap<String, u32> = BTreeMap::new();
        for (item, n) in self.output.items() {
            if let Some(key) = keys.key_of(item).filter(|_| n > 0) {
                *output.entry(key).or_default() += n;
            }
        }
        if input.is_empty() && output.is_empty() {
            return None;
        }
        let mut w = Writer::new();
        write_items(&mut w, &input);
        write_items(&mut w, &output);
        Some(w.finish())
    }

    fn import(
        &mut self,
        version: u8,
        bytes: &[u8],
        keys: &dyn ItemKeys,
    ) -> Result<(), PayloadError> {
        if version > VERSION {
            return Err(PayloadError::UnknownVersion(version));
        }
        if !self.input.items().is_empty() || !self.output.items().is_empty() {
            return Err(PayloadError::Invalid("机器不是刚放下的空状态".into()));
        }
        let mut r = Reader::new(bytes);
        let resolve = |list: Vec<(String, u32)>| -> BTreeMap<u32, u32> {
            let mut m = BTreeMap::new();
            for (key, n) in list {
                // A key this item table does not know is skipped.
                if let Some(id) = keys.id_of(&key) {
                    *m.entry(id).or_default() += n;
                }
            }
            m
        };
        let input = resolve(read_items(&mut r)?);
        let output = resolve(read_items(&mut r)?);
        // Check everything fits before touching the machine.
        for (&item, &n) in &input {
            if self.input.space(item) < n {
                return Err(PayloadError::Invalid("输入槽放不下".into()));
            }
        }
        for (&item, &n) in &output {
            if self.output.space(item) < n {
                return Err(PayloadError::Invalid("输出槽放不下".into()));
            }
        }
        for (item, n) in input {
            self.input.insert(item, n);
        }
        for (item, n) in output {
            self.output.insert(item, n);
        }
        Ok(())
    }
}
