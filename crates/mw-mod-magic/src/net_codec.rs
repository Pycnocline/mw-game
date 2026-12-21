//! 存储网络系统的二进制存档：终端（沿用终端自己的编码）加端口。

use crate::net_port::{Port, PortKind};
use crate::store_codec::{byte_kind, kind_byte, put_amounts, Reader};
use mw_magic::magic_essence_network_storage::Kind;
use mw_runtime::BlockPos;

const VERSION: u8 = 1;
const NONE: u8 = 254;

pub(crate) fn put_pos(out: &mut Vec<u8>, p: BlockPos) {
    for v in [p.x, p.y, p.z] {
        out.extend(v.to_le_bytes());
    }
}

pub(crate) fn get_pos(r: &mut Reader<'_>) -> Result<BlockPos, String> {
    Ok(BlockPos::new(r.i32()?, r.i32()?, r.i32()?))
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

pub(crate) fn encode_port(p: &Port) -> Vec<u8> {
    let mut out = vec![kind_code(p.kind)];
    match p.link {
        Some(l) => {
            out.push(1);
            put_pos(&mut out, l);
        }
        None => out.push(0),
    }
    put_amounts(&mut out, &p.buf);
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

pub(crate) fn decode_port(bytes: &[u8]) -> Result<Port, String> {
    let mut r = Reader(bytes);
    let mut p = Port::new(code_kind(r.u8()?)?);
    if r.u8()? == 1 {
        p.link = Some(get_pos(&mut r)?);
    }
    p.buf = r.amounts()?;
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

/// 整个系统：版本、结算时刻、终端表、端口表。
pub(crate) fn put_block(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend((bytes.len() as u32).to_le_bytes());
    out.extend(bytes);
}

pub(crate) fn get_block(r: &mut Reader<'_>) -> Result<Vec<u8>, String> {
    let n = r.u32()? as usize;
    Ok(r.take(n)?.to_vec())
}

pub(crate) const SAVE_VERSION: u8 = VERSION;
