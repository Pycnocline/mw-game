//! 牧场编码：v2 段（唯一写编码器）与单机旧域 `husbandry_pens` v1 的读取器。
use crate::coords;
use crate::host::PenPos;
use crate::pasture::{species_index, Pasture, PenEntry, PASTURE_SPECIES};
use mw_genome::{Dec, Enc};
use mw_husbandry::{Pen, Trough};
use std::collections::{BTreeMap, BTreeSet};

fn count(d: &mut Dec<'_>, max: usize, what: &str) -> Result<usize, String> {
    let n = d.u32()? as usize;
    if n > max {
        return Err(format!("{what}数量越界 {n}"));
    }
    Ok(n)
}
fn bounded_species(pen: &Pen, max_species: usize) -> Result<(), String> {
    match pen.max_species() {
        Some(s) if usize::from(s) >= max_species => Err(format!("未知物种下标 {s}")),
        _ => Ok(()),
    }
}
fn read_entry(d: &mut Dec<'_>, max_species: usize) -> Result<PenEntry, String> {
    let pen = Pen::decode(d)?;
    bounded_species(&pen, max_species)?;
    let mut trough = Trough::default();
    for _ in 0..d.u32()? {
        trough.0.insert(d.str()?.to_owned(), d.u32()?);
    }
    let mut actors = BTreeSet::new();
    for _ in 0..d.u32()? {
        actors.insert(d.u64()?);
    }
    let mut produced = BTreeMap::new();
    for _ in 0..d.u32()? {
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
fn read_pens(d: &mut Dec<'_>, p: &mut Pasture, max_species: usize) -> Result<(), String> {
    for _ in 0..d.u32()? {
        let pos: PenPos = [coords::take(d)?, coords::take(d)?, coords::take(d)?];
        if p.pens.insert(pos, read_entry(d, max_species)?).is_some() {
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
            for &v in pos {
                coords::put(e, v);
            }
            write_entry(e, entry);
        }
    }
    /// 读取 v2 牧场段。接受当前物种表及其历史前缀，顺序不一致即报错，不做猜测映射。
    pub fn decode(d: &mut Dec<'_>) -> Result<Self, String> {
        let n = count(d, PASTURE_SPECIES.len(), "物种表")?;
        if n == 0 {
            return Err("牧场物种表与当前规则不一致".into());
        }
        for i in 0..n {
            if species_index(d.str()?) != Some(i as u16) {
                return Err("牧场物种表与当前规则不一致".into());
            }
        }
        let mut p = Self::new();
        read_pens(d, &mut p, n)?;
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
        read_pens(&mut d, &mut p, 2)?;
        d.finish()?;
        Ok(p)
    }
}
