//! 农场管理器站点的存档字节：请求箱在前，其余字段在后。
use super::{Cell, FarmManager, Zone, MAX_MODULES, PROBE_MS};
use mw_crops::Plot;
use mw_genome::{Dec, Enc};
use mw_runtime::sites::world_link::Outbox;
use std::collections::BTreeMap;

/// 农区内部最多格数（15×15 的内部）。
const MAX_CELLS: u32 = 13 * 13;

impl FarmManager {
    pub(super) fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.out.encode_into(&mut bytes);
        let mut e = Enc::new();
        e.u64(self.now)
            .u64(self.probe)
            .u32(self.fertilizer)
            .u32(self.water_micro)
            .u8(self.zones.len() as u8);
        for z in &self.zones {
            e.u8(z.trees.into()).str(z.choice.as_deref().unwrap_or(""));
        }
        e.u32(self.cells.len() as u32);
        for c in &self.cells {
            match c {
                Cell::Empty => {
                    e.u8(0);
                }
                Cell::Crop(p) => {
                    e.u8(1);
                    p.encode(&mut e);
                }
                Cell::Tree(due) => {
                    e.u8(2).u64(*due);
                }
            }
        }
        e.u32(self.outputs.len() as u32);
        for (k, n) in &self.outputs {
            e.str(k).u64(*n);
        }
        bytes.extend(e.finish());
        bytes
    }
    pub(super) fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let mut rest = bytes;
        let out = Outbox::decode_from(&mut rest)?;
        let mut d = Dec::new(rest);
        let (now, probe) = (d.u64()?, d.u64()?);
        let (fertilizer, water_micro) = (d.u32()?, d.u32()?);
        let count = usize::from(d.u8()?);
        if count > MAX_MODULES || probe >= PROBE_MS {
            return Err("农场管理器存档非法".into());
        }
        let mut zones = Vec::new();
        for _ in 0..count {
            let trees = d.u8()? == 1;
            let choice = d.str()?.to_owned();
            zones.push(Zone {
                trees,
                choice: (!choice.is_empty()).then_some(choice),
            });
        }
        let len = d.u32()?;
        if len > MAX_CELLS {
            return Err("农区格数超限".into());
        }
        let mut cells = Vec::new();
        for _ in 0..len {
            cells.push(match d.u8()? {
                0 => Cell::Empty,
                1 => Cell::Crop(Plot::decode(&mut d)?),
                2 => Cell::Tree(d.u64()?),
                _ => return Err("未知农区格".into()),
            });
        }
        let mut outputs = BTreeMap::new();
        for _ in 0..d.u32()? {
            let k = d.str()?.to_owned();
            outputs.insert(k, d.u64()?);
        }
        d.finish()?;
        Ok(Self {
            zones,
            cells,
            fertilizer,
            water_micro,
            outputs,
            now,
            probe,
            out,
        })
    }
}
