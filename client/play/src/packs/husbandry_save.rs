//! 畜栏与饲槽台账的版本化编解码（复用 `mw_husbandry::Pen` 与 `mw_genome` 编码器）。

use mw_genome::{Dec, Enc};
use mw_husbandry::{Pen, Trough};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

const SAVE_VERSION: u32 = 1;
const MAX_PENS: usize = 100_000;
const MAX_ITEMS: usize = 10_000;

/// 单个饲槽关联的畜栏运行态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PenEntry {
    pub pen: Pen,
    pub trough: Trough,
    pub actors: BTreeSet<u64>,
    pub produced: BTreeMap<String, u32>,
}

pub(crate) fn encode_pens(pens: &BTreeMap<BlockPos, PenEntry>) -> Vec<u8> {
    let mut e = Enc::default();
    e.u32(SAVE_VERSION).u32(pens.len() as u32);
    for (pos, entry) in pens {
        e.u32(pos.x as u32).u32(pos.y as u32).u32(pos.z as u32);
        entry.pen.encode(&mut e);
        e.u32(entry.trough.0.len() as u32);
        for (k, &v) in &entry.trough.0 {
            e.str(k).u32(v);
        }
        e.u32(entry.actors.len() as u32);
        for &id in &entry.actors {
            e.u64(id);
        }
        e.u32(entry.produced.len() as u32);
        for (k, &v) in &entry.produced {
            e.str(k).u32(v);
        }
    }
    e.finish()
}

pub(crate) fn decode_pens(bytes: &[u8]) -> Result<BTreeMap<BlockPos, PenEntry>, String> {
    let mut d = Dec::new(bytes);
    let version = d.u32()?;
    if version != SAVE_VERSION {
        return Err(format!("不支持的畜栏存档版本 {version}"));
    }
    let count = d.u32()? as usize;
    if count > MAX_PENS {
        return Err(format!("畜栏数量越界 {count}"));
    }
    let mut out = BTreeMap::new();
    for _ in 0..count {
        let pos = BlockPos::new(d.u32()? as i32, d.u32()? as i32, d.u32()? as i32);
        let pen = Pen::decode(&mut d)?;
        let trough_len = d.u32()? as usize;
        if trough_len > MAX_ITEMS {
            return Err("饲槽条目数量越界".into());
        }
        let mut trough = Trough::default();
        for _ in 0..trough_len {
            trough.0.insert(d.str()?.to_owned(), d.u32()?);
        }
        let actor_len = d.u32()? as usize;
        if actor_len > MAX_ITEMS {
            return Err("畜栏生物数量越界".into());
        }
        let mut actors = BTreeSet::new();
        for _ in 0..actor_len {
            actors.insert(d.u64()?);
        }
        let prod_len = d.u32()? as usize;
        if prod_len > MAX_ITEMS {
            return Err("畜栏产出数量越界".into());
        }
        let mut produced = BTreeMap::new();
        for _ in 0..prod_len {
            produced.insert(d.str()?.to_owned(), d.u32()?);
        }
        out.insert(
            pos,
            PenEntry {
                pen,
                trough,
                actors,
                produced,
            },
        );
    }
    Ok(out)
}
