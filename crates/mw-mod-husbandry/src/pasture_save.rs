//! 牧场编码：v2 段（唯一写编码器）与单机旧域 `husbandry_pens` v1 的读取器。
use crate::host::PenPos;
use crate::pasture::{species_index, Pasture, PenEntry, PASTURE_SPECIES};
use mw_genome::{Dec, Enc};
use mw_husbandry::{Pen, Trough};
use std::collections::{BTreeMap, BTreeSet};

const MAX_PENS: usize = 100_000;
const MAX_ITEMS: usize = 10_000;

fn count(d: &mut Dec<'_>, max: usize, what: &str) -> Result<usize, String> {
    let n = d.u32()? as usize;
    if n > max {
        return Err(format!("{what}数量越界 {n}"));
    }
    Ok(n)
}
fn bounded_species(pen: &Pen) -> Result<(), String> {
    match pen.max_species() {
        Some(s) if usize::from(s) >= PASTURE_SPECIES.len() => Err(format!("未知物种下标 {s}")),
        _ => Ok(()),
    }
}
fn read_entry(d: &mut Dec<'_>) -> Result<PenEntry, String> {
    let pen = Pen::decode(d)?;
    bounded_species(&pen)?;
    let mut trough = Trough::default();
    for _ in 0..count(d, MAX_ITEMS, "饲槽条目")? {
        trough.0.insert(d.str()?.to_owned(), d.u32()?);
    }
    let mut actors = BTreeSet::new();
    for _ in 0..count(d, MAX_ITEMS, "畜栏生物")? {
        actors.insert(d.u64()?);
    }
    let mut produced = BTreeMap::new();
    for _ in 0..count(d, MAX_ITEMS, "畜栏产出")? {
        produced.insert(d.str()?.to_owned(), d.u32()?);
    }
    Ok(PenEntry {
        pen,
        trough,
        actors,
        produced,
    })
}
fn write_entry(e: &mut Enc, entry: &PenEntry) {
    entry.pen.encode(e);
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
fn read_pens(d: &mut Dec<'_>, p: &mut Pasture) -> Result<(), String> {
    for _ in 0..count(d, MAX_PENS, "畜栏")? {
        let pos: PenPos = [d.u32()? as i32, d.u32()? as i32, d.u32()? as i32];
        if p.pens.insert(pos, read_entry(d)?).is_some() {
            return Err(format!("畜栏坐标重复 {pos:?}"));
        }
    }
    Ok(())
}

impl Pasture {
    /// 写入 v2 牧场段：物种表、畜栏数，随后按坐标有序的各畜栏。
    pub fn encode(&self, e: &mut Enc) {
        e.u32(PASTURE_SPECIES.len() as u32);
        for name in PASTURE_SPECIES {
            e.str(name);
        }
        e.u32(self.pens.len() as u32);
        for (pos, entry) in &self.pens {
            e.u32(pos[0] as u32).u32(pos[1] as u32).u32(pos[2] as u32);
            write_entry(e, entry);
        }
    }
    /// 读取 v2 牧场段。物种表与当前规则不一致即报错，不做猜测映射。
    pub fn decode(d: &mut Dec<'_>) -> Result<Self, String> {
        let n = count(d, PASTURE_SPECIES.len(), "物种表")?;
        for i in 0..n {
            if species_index(d.str()?) != Some(i as u16) {
                return Err("牧场物种表与当前规则不一致".into());
            }
        }
        if n != PASTURE_SPECIES.len() {
            return Err("牧场物种表与当前规则不一致".into());
        }
        let mut p = Self::new();
        read_pens(d, &mut p)?;
        Ok(p)
    }
    /// 读取单机旧域 `husbandry_pens` v1。坐标重复或物种下标越界即报错，迁移停止。
    pub fn from_legacy(bytes: &[u8]) -> Result<Self, String> {
        let mut d = Dec::new(bytes);
        let version = d.u32()?;
        if version != 1 {
            return Err(format!("不支持的畜栏存档版本 {version}"));
        }
        let mut p = Self::new();
        read_pens(&mut d, &mut p)?;
        d.finish()?;
        Ok(p)
    }
}
