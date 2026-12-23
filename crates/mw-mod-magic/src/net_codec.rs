//! 存储网络系统的二进制存档：终端（沿用终端自己的编码）加端口。

use crate::net::EssenceNet;
use crate::net_bench_codec::{decode_bench, encode_bench};
use crate::net_pipe::{Dir, Pipe, PumpUnit};
use crate::net_port::{Port, PortKind};
use crate::net_tank::{Tank, TankKind};
use crate::store::EssenceStore;
use crate::store_codec::{byte_kind, kind_byte, put_amounts, Reader};
use mw_magic::magic_essence_network_storage::Kind;
use mw_runtime::sites::Site;
use mw_runtime::BlockPos;

const VERSION: u8 = 5;
/// 旧格式版本，读入后下次写成当前版本：v1 没有谐罐段、端口不带罐位置，v2 没有管段表和泵表，
/// v3 没有工作台表，v4 的工作台不带缓存、箱子与配方。
const NO_TANKS: u8 = 1;
const NO_PIPES: u8 = 2;
const NO_BENCHES: u8 = 3;
pub(crate) const NO_CHEST: u8 = 4;
const NONE: u8 = 254;

fn put_pos(out: &mut Vec<u8>, p: BlockPos) {
    mw_runtime::put3(out, [p.x, p.y, p.z]);
}

pub(crate) fn get_pos(r: &mut Reader<'_>) -> Result<BlockPos, String> {
    let [x, y, z] = mw_runtime::take3(&mut r.0).map_err(|e| e.to_string())?;
    Ok(BlockPos::new(x, y, z))
}

fn kind_code(k: PortKind) -> u8 {
    match k {
        PortKind::Converter => 0,
        PortKind::Supply => 1,
        PortKind::Import => 2,
        PortKind::Export => 3,
    }
}

fn code_kind(b: u8) -> Result<PortKind, String> {
    [
        PortKind::Converter,
        PortKind::Supply,
        PortKind::Import,
        PortKind::Export,
    ]
    .into_iter()
    .find(|k| kind_code(*k) == b)
    .ok_or_else(|| "未知端口种类".to_owned())
}

fn encode_port(p: &Port) -> Vec<u8> {
    let mut out = vec![kind_code(p.kind)];
    match p.link {
        Some(l) => {
            out.push(1);
            put_pos(&mut out, l);
        }
        None => out.push(0),
    }
    put_amounts(&mut out, &p.buf);
    match p.tank {
        Some(t) => {
            out.push(1);
            put_pos(&mut out, t);
        }
        None => out.push(0),
    }
    out.push(p.out.map_or(NONE, kind_byte));
    out.push(p.allow.len() as u8);
    out.extend(p.allow.iter().map(|k| kind_byte(*k)));
    put_amounts(&mut out, &p.keep);
    put_amounts(&mut out, &p.target);
    match p.batch {
        Some(b) => {
            out.push(1);
            out.extend(b.to_le_bytes());
        }
        None => out.push(0),
    }
    out
}

fn decode_port(bytes: &[u8], version: u8) -> Result<Port, String> {
    let mut r = Reader(bytes);
    let mut p = Port::new(code_kind(r.u8()?)?);
    if r.u8()? == 1 {
        p.link = Some(get_pos(&mut r)?);
    }
    p.buf = r.amounts()?;
    if version > NO_TANKS && r.u8()? == 1 {
        p.tank = Some(get_pos(&mut r)?);
    }
    let o = r.u8()?;
    p.out = (o != NONE)
        .then(|| byte_kind(o).ok_or("未知谐质编号"))
        .transpose()?;
    for _ in 0..r.u8()? {
        let k: Kind = byte_kind(r.u8()?).ok_or("未知谐质编号")?;
        if p.allow.contains(&k) {
            return Err("白名单重复".into());
        }
        p.allow.push(k);
    }
    p.keep = r.amounts()?;
    p.target = r.amounts()?;
    if r.u8()? == 1 {
        p.batch = Some(r.u32()?);
    }
    if !r.0.is_empty() {
        return Err("端口存档有多余字节".into());
    }
    let held: u32 = p.buf.values().sum();
    if held > crate::tuning::PORT_BUFFER {
        return Err("端口缓冲超出容量".into());
    }
    Ok(p)
}

fn put_block(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend((bytes.len() as u32).to_le_bytes());
    out.extend(bytes);
}

fn get_block(r: &mut Reader<'_>) -> Result<Vec<u8>, String> {
    let n = r.u32()? as usize;
    Ok(r.take(n)?.to_vec())
}

fn put_tank(out: &mut Vec<u8>, t: &Tank) {
    out.push(TankKind::ALL.iter().position(|k| *k == t.kind).unwrap_or(0) as u8);
    put_amounts(out, &t.held);
}

fn get_tank(r: &mut Reader<'_>) -> Result<Tank, String> {
    let kind = *TankKind::ALL
        .get(usize::from(r.u8()?))
        .ok_or("未知谐罐档位")?;
    let mut t = Tank::new(kind);
    t.held = r.amounts()?;
    if t.held.len() > 1 || t.held.values().sum::<u32>() > kind.capacity() {
        return Err("谐罐存量不合法".into());
    }
    Ok(t)
}

fn get_pipe(r: &mut Reader<'_>) -> Result<Pipe, String> {
    let mut pipe = Pipe::default();
    for _ in 0..r.u8()? {
        let k: Kind = byte_kind(r.u8()?).ok_or("未知谐质编号")?;
        if pipe.allow.contains(&k) {
            return Err("白名单重复".into());
        }
        pipe.allow.push(k);
    }
    Ok(pipe)
}

/// 整个系统：版本、结算时刻、终端、谐罐、管段、泵、工作台、端口各一张表。
impl EssenceNet {
    pub(crate) fn encode(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        out.extend(self.settled.to_le_bytes());
        out.push(u8::from(self.active));
        out.extend((self.terminals.len() as u32).to_le_bytes());
        for (p, t) in &self.terminals {
            put_pos(&mut out, *p);
            put_block(&mut out, &t.encode());
        }
        out.extend((self.tanks.len() as u32).to_le_bytes());
        for (p, t) in &self.tanks {
            put_pos(&mut out, *p);
            put_tank(&mut out, t);
        }
        out.extend((self.pipes.len() as u32).to_le_bytes());
        for (p, s) in &self.pipes {
            put_pos(&mut out, *p);
            out.push(s.allow.len() as u8);
            out.extend(s.allow.iter().map(|k| kind_byte(*k)));
        }
        out.extend((self.pumps.len() as u32).to_le_bytes());
        for (p, u) in &self.pumps {
            put_pos(&mut out, *p);
            out.push(Dir::ALL.iter().position(|d| *d == u.dir).unwrap_or(0) as u8);
        }
        out.extend((self.benches.len() as u32).to_le_bytes());
        for (p, b) in &self.benches {
            put_pos(&mut out, *p);
            put_block(&mut out, &encode_bench(b));
        }
        out.extend((self.ports.len() as u32).to_le_bytes());
        for (p, v) in &self.ports {
            put_pos(&mut out, *p);
            put_block(&mut out, &encode_port(v));
        }
        out
    }

    pub(crate) fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader(bytes);
        let version = r.u8()?;
        if !(NO_TANKS..=VERSION).contains(&version) {
            return Err("存档版本不符".into());
        }
        let mut out = Self {
            settled: u64::from_le_bytes(r.take(8)?.try_into().unwrap()),
            active: r.u8()? == 1,
            ..Self::default()
        };
        for _ in 0..r.u32()? {
            let p = get_pos(&mut r)?;
            let t = EssenceStore::decode(&get_block(&mut r)?)?;
            if out.occupied(p) {
                return Err("存档重复占用同一位置".into());
            }
            out.terminals.insert(p, t);
        }
        let tanks = if version > NO_TANKS { r.u32()? } else { 0 };
        for _ in 0..tanks {
            let p = get_pos(&mut r)?;
            let t = get_tank(&mut r)?;
            if out.occupied(p) {
                return Err("存档重复占用同一位置".into());
            }
            out.tanks.insert(p, t);
        }
        let pipes = if version > NO_PIPES { r.u32()? } else { 0 };
        for _ in 0..pipes {
            let p = get_pos(&mut r)?;
            let pipe = get_pipe(&mut r)?;
            if out.occupied(p) {
                return Err("存档重复占用同一位置".into());
            }
            out.pipes.insert(p, pipe);
        }
        let pumps = if version > NO_PIPES { r.u32()? } else { 0 };
        for _ in 0..pumps {
            let p = get_pos(&mut r)?;
            let dir = *Dir::ALL.get(usize::from(r.u8()?)).ok_or("未知朝向")?;
            if out.occupied(p) {
                return Err("存档重复占用同一位置".into());
            }
            out.pumps.insert(p, PumpUnit { dir });
        }
        let benches = if version > NO_BENCHES { r.u32()? } else { 0 };
        for _ in 0..benches {
            let p = get_pos(&mut r)?;
            let bench = decode_bench(&get_block(&mut r)?, version)?;
            if out.occupied(p) {
                return Err("存档重复占用同一位置".into());
            }
            if bench.link.is_some_and(|l| !out.terminals.contains_key(&l)) {
                return Err("工作台连着不存在的终端".into());
            }
            out.benches.insert(p, bench);
        }
        for _ in 0..r.u32()? {
            let p = get_pos(&mut r)?;
            let port = decode_port(&get_block(&mut r)?, version)?;
            if out.occupied(p) {
                return Err("存档重复占用同一位置".into());
            }
            let known = |t| out.tanks.contains_key(&t) || out.benches.contains_key(&t);
            if port.link.is_some_and(|l| !out.terminals.contains_key(&l))
                || port.tank.is_some_and(|t| !known(t))
            {
                return Err("端口连着不存在的设备".into());
            }
            out.ports.insert(p, port);
        }
        if !r.0.is_empty() {
            return Err("存档尾部有多余数据".into());
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests;
