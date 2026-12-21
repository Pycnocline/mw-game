//! 自动工作台的存档编码。

use crate::net_bench::{Bench, BenchStage, Recipe};
use crate::net_codec::NO_CHEST;
use crate::store_codec::{put_amounts, Reader};
use mw_magic::magic_essence_network_storage_later::ExtractPattern;
use mw_runtime::BlockPos;

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as u16).to_le_bytes());
    out.extend(s.as_bytes());
}

fn get_str(r: &mut Reader<'_>) -> Result<String, String> {
    let n = u16::from_le_bytes(r.take(2)?.try_into().unwrap());
    String::from_utf8(r.take(usize::from(n))?.to_vec()).map_err(|_| "物品名不是 UTF-8".into())
}

pub(crate) fn encode_bench(b: &Bench) -> Vec<u8> {
    let mut out = Vec::new();
    match b.link {
        Some(l) => {
            out.push(1);
            for v in [l.x, l.y, l.z] {
                out.extend(v.to_le_bytes());
            }
        }
        None => out.push(0),
    }
    put_amounts(&mut out, &b.need);
    match b.batch {
        Some(n) => {
            out.push(1);
            out.extend(n.to_le_bytes());
        }
        None => out.push(0),
    }
    match &b.stage {
        BenchStage::Idle => out.push(0),
        BenchStage::Ready => out.push(1),
        BenchStage::Craft => out.push(3),
        BenchStage::Paused(miss) => {
            out.push(2);
            put_amounts(&mut out, miss);
        }
    }
    out.extend(b.done.to_le_bytes());
    out.extend((b.patterns.len() as u16).to_le_bytes());
    for p in &b.patterns {
        put_str(&mut out, &p.item);
        put_amounts(&mut out, &p.yields);
    }
    out.extend((b.scrap.len() as u16).to_le_bytes());
    for (item, n) in &b.scrap {
        put_str(&mut out, item);
        out.extend(n.to_le_bytes());
    }
    put_amounts(&mut out, &b.held);
    match b.chest {
        Some(c) => {
            out.push(1);
            for v in [c.x, c.y, c.z] {
                out.extend(v.to_le_bytes());
            }
        }
        None => out.push(0),
    }
    match &b.recipe {
        Some(recipe) => {
            out.push(1);
            put_item(&mut out, &recipe.output);
            out.extend((recipe.inputs.len() as u16).to_le_bytes());
            for i in &recipe.inputs {
                put_item(&mut out, i);
            }
        }
        None => out.push(0),
    }
    out
}

fn put_item(out: &mut Vec<u8>, i: &(String, u32)) {
    put_str(out, &i.0);
    out.extend(i.1.to_le_bytes());
}

fn get_item(r: &mut Reader<'_>) -> Result<(String, u32), String> {
    Ok((get_str(r)?, r.u32()?))
}

pub(crate) fn decode_bench(bytes: &[u8], version: u8) -> Result<Bench, String> {
    let mut r = Reader(bytes);
    let mut b = Bench::default();
    if r.u8()? == 1 {
        b.link = Some(BlockPos::new(r.i32()?, r.i32()?, r.i32()?));
    }
    b.need = r.amounts()?;
    if r.u8()? == 1 {
        b.batch = Some(r.u32()?);
    }
    b.stage = match r.u8()? {
        0 => BenchStage::Idle,
        1 => BenchStage::Ready,
        2 => BenchStage::Paused(r.amounts()?),
        3 => BenchStage::Craft,
        _ => return Err("未知工作台状态".into()),
    };
    b.done = r.u32()?;
    for _ in 0..u16::from_le_bytes(r.take(2)?.try_into().unwrap()) {
        let item = get_str(&mut r)?;
        let yields = r.amounts()?;
        b.patterns.push(ExtractPattern { item, yields });
    }
    for _ in 0..u16::from_le_bytes(r.take(2)?.try_into().unwrap()) {
        let item = get_str(&mut r)?;
        b.scrap.insert(item, r.u32()?);
    }
    if version > NO_CHEST {
        b.held = r.amounts()?;
        if r.u8()? == 1 {
            b.chest = Some(BlockPos::new(r.i32()?, r.i32()?, r.i32()?));
        }
        if r.u8()? == 1 {
            let output = get_item(&mut r)?;
            let mut inputs = Vec::new();
            for _ in 0..u16::from_le_bytes(r.take(2)?.try_into().unwrap()) {
                inputs.push(get_item(&mut r)?);
            }
            b.recipe = Some(Recipe { output, inputs });
        }
    }
    if !r.0.is_empty() {
        return Err("工作台存档有多余字节".into());
    }
    Ok(b)
}
