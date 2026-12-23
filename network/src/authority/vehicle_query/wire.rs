//! 载具查询的字节格式，全部小端。长度先于分配核对，多余的字节一律拒绝。
use super::forms::{count, end, flag, level, option, put_pose, read_level, read_pose};
use anyhow::{anyhow, ensure, Result};
use mw_fleet::{Gauge, Heading, VehicleAsk, VehicleBlocks, VehicleFrame, VehicleView, MOST};
use mw_save::{Reader, Writer};
use mw_space_store::Space;
use std::collections::BTreeMap;

/// 只回这么多格以内的载具。
pub const VEHICLE_RANGE: f64 = 192.0;
/// 一次回复最多多少辆。
pub(super) const MAX_VEHICLES: usize = 128;
/// 一次回复最多带多少格方块，至少装得下最大的一辆。
pub(super) const MAX_CELLS: usize = MOST;
/// 请求最长多少字节，不含标记和票据。
pub(crate) const MAX_ASK: usize = 8 + 4 + MAX_VEHICLES * 12;
/// 回复最长多少字节。
pub(crate) const MAX_FRAME: usize = 1 << 20;
/// 捎给玩家的话最长多少字节。
const MAX_TOLD: usize = 512;

pub(super) fn blocks_of(space: &Space, names: &[String]) -> VehicleBlocks {
    let mut out = VehicleBlocks::default();
    let mut index = BTreeMap::new();
    for (p, block) in space.cells() {
        let i = *index.entry(block).or_insert_with(|| {
            let name = names.get(block.0 as usize);
            out.names.push(name.cloned().unwrap_or_default());
            (out.names.len() - 1) as u16
        });
        out.cells.push(([p.x, p.y, p.z], i));
    }
    out
}

/// 请求里票据之后的部分。
pub(crate) fn encode_ask(ask: &VehicleAsk) -> Vec<u8> {
    let mut w = Writer::new();
    let known = &ask.known[..ask.known.len().min(MAX_VEHICLES)];
    w.u32(known.len() as u32);
    for (key, revision) in known {
        w.u32(*key).u64(*revision);
    }
    w.finish()
}

pub(super) fn decode_ask(bytes: &[u8]) -> Result<VehicleAsk> {
    read_ask(bytes).map_err(|e| anyhow!("vehicle request: {e}"))
}

fn read_ask(bytes: &[u8]) -> Result<VehicleAsk, String> {
    let mut r = Reader::new(bytes);
    let mut ask = VehicleAsk::default();
    for _ in 0..count(&mut r, MAX_VEHICLES)? {
        ask.known.push((r.u32()?, r.u64()?));
    }
    end(&r)?;
    Ok(ask)
}

pub(super) fn encode_frame(f: &VehicleFrame) -> Vec<u8> {
    let mut w = Writer::new();
    w.u64(f.now_ms).str(&f.dim);
    option(&mut w, f.driving, |w, v| {
        w.u32(v);
    });
    let g = f.gauge;
    let lit = [g.loads, g.unloads, g.plugged];
    let bits = lit.iter().enumerate().map(|(i, &on)| u8::from(on) << i);
    w.u8(bits.sum());
    option(&mut w, g.power, |w, p| {
        w.u8(p);
    });
    option(&mut w, f.told.as_deref(), |w, v| {
        let mut end = v.len().min(MAX_TOLD);
        while !v.is_char_boundary(end) {
            end -= 1;
        }
        w.str(&v[..end]);
    });
    w.u32(f.vehicles.len() as u32);
    for v in &f.vehicles {
        w.u32(v.key).u64(v.revision);
        option(&mut w, v.core, |w, c| {
            w.i32(c[0]).i32(c[1]).i32(c[2]);
        });
        w.u8(v.heading.code());
        option(&mut w, v.driver, |w, d| {
            w.u64(d);
        });
        for x in v.levers {
            w.u8(level(x));
        }
        put_pose(&mut w, &v.pose);
        option(&mut w, v.blocks.as_ref(), |w, b| {
            w.u32(b.names.len() as u32);
            for n in &b.names {
                w.str(n);
            }
            w.u32(b.cells.len() as u32);
            for (p, i) in &b.cells {
                w.i32(p[0]).i32(p[1]).i32(p[2]).u32(u32::from(*i));
            }
        });
    }
    w.finish()
}

pub(crate) fn decode_frame(bytes: &[u8]) -> Result<VehicleFrame> {
    ensure!(bytes.len() <= MAX_FRAME, "vehicle reply too large");
    read_frame(bytes).map_err(|e| anyhow!("vehicle reply: {e}"))
}

fn read_frame(bytes: &[u8]) -> Result<VehicleFrame, String> {
    let mut r = Reader::new(bytes);
    let mut f = VehicleFrame {
        now_ms: r.u64()?,
        dim: r.str()?.to_owned(),
        ..VehicleFrame::default()
    };
    if flag(&mut r)? {
        f.driving = Some(r.u32()?);
    }
    f.gauge = read_gauge(&mut r)?;
    if flag(&mut r)? {
        f.told = Some(r.str()?.to_owned());
    }
    for _ in 0..count(&mut r, MAX_VEHICLES)? {
        f.vehicles.push(read_view(&mut r)?);
    }
    end(&r)?;
    Ok(f)
}

fn read_gauge(r: &mut Reader<'_>) -> Result<Gauge, String> {
    let bits = r.u8()?;
    if bits > 7 {
        return Err("对接状况不认识".into());
    }
    let power = if flag(r)? { Some(r.u8()?) } else { None };
    if power.is_some_and(|p| p > 100) {
        return Err("电量超过百分之百".into());
    }
    Ok(Gauge {
        loads: bits & 1 != 0,
        unloads: bits & 2 != 0,
        plugged: bits & 4 != 0,
        power,
    })
}

fn read_view(r: &mut Reader<'_>) -> Result<VehicleView, String> {
    let (key, revision) = (r.u32()?, r.u64()?);
    let core = if flag(r)? { Some(cell(r)?) } else { None };
    let heading = Heading::from_code(r.u8()?).ok_or("车头朝向不对")?;
    let driver = if flag(r)? { Some(r.u64()?) } else { None };
    let levers = [read_level(r)?, read_level(r)?, read_level(r)?];
    let pose = read_pose(r)?;
    let blocks = if flag(r)? {
        Some(read_blocks(r)?)
    } else {
        None
    };
    Ok(VehicleView {
        key,
        revision,
        core,
        heading,
        driver,
        levers,
        pose,
        blocks,
    })
}

fn read_blocks(r: &mut Reader<'_>) -> Result<VehicleBlocks, String> {
    let mut b = VehicleBlocks::default();
    for _ in 0..count(r, MAX_CELLS)? {
        b.names.push(r.str()?.to_owned());
    }
    for _ in 0..count(r, MAX_CELLS)? {
        let at = cell(r)?;
        let i = u16::try_from(r.u32()?).map_err(|_| "方块序号太大")?;
        if usize::from(i) >= b.names.len() {
            return Err("方块序号超出名单".into());
        }
        b.cells.push((at, i));
    }
    Ok(b)
}

fn cell(r: &mut Reader<'_>) -> Result<[i32; 3], String> {
    Ok([r.i32()?, r.i32()?, r.i32()?])
}

#[cfg(test)]
mod tests;
