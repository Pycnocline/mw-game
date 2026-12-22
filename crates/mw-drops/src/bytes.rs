//! 掉落物的存档编码：版本、个数、下一个编号，然后每个掉落物一条定长记录。
//!
//! - 版本 1：只有基础掉落物记录。
//! - 版本 2：追加不透明数据表（个数 u32，每条 id u64 + data u32）。
//! - 版本 3：追加数据表（允许 0 条）与空间归属表（个数 u32，每条 id u64 + dim + space + frame）。
//!
//! 无附加数据且全在普通世界时仍写版本 1，字节与旧版完全相同。

use crate::drops::ItemDrop;
use crate::loc::DropLocation;
use std::collections::BTreeMap;

const VERSION: u32 = 1;
const VERSION_DATA: u32 = 2;
const VERSION_LOC: u32 = 3;
const RECORD: usize = 4 * 3 + 4 * 3 + 4 + 4 + 4 + 4 + 8;

/// 存档读不出来的原因。
#[derive(Debug, PartialEq, Eq)]
pub struct DecodeError(pub &'static str);

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

fn push_str(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as u32).to_le_bytes());
    out.extend(s.as_bytes());
}

fn read_str<'a>(bytes: &'a [u8], at: &mut usize) -> Result<&'a str, DecodeError> {
    let raw = bytes
        .get(*at..*at + 4)
        .and_then(|s| s.try_into().ok())
        .ok_or(DecodeError("掉落物位置表太短"))?;
    let n = u32::from_le_bytes(raw) as usize;
    *at += 4;
    let slice = bytes
        .get(*at..*at + n)
        .ok_or(DecodeError("掉落物位置表太短"))?;
    *at += n;
    std::str::from_utf8(slice).map_err(|_| DecodeError("掉落物位置文本非法"))
}

pub(crate) fn encode(
    list: &[ItemDrop],
    next: u64,
    data: &BTreeMap<u64, u32>,
    locs: &BTreeMap<u64, DropLocation>,
) -> Vec<u8> {
    let version = if !locs.is_empty() {
        VERSION_LOC
    } else if !data.is_empty() {
        VERSION_DATA
    } else {
        VERSION
    };
    let mut out = Vec::with_capacity(16 + list.len() * RECORD);
    out.extend(version.to_le_bytes());
    out.extend((list.len() as u32).to_le_bytes());
    out.extend(next.to_le_bytes());
    for d in list {
        d.pos
            .iter()
            .chain(&d.vel)
            .for_each(|v| out.extend(v.to_le_bytes()));
        out.extend(d.item.to_le_bytes());
        out.extend(d.count.to_le_bytes());
        out.extend(d.age.to_le_bytes());
        out.extend(d.delay.to_le_bytes());
        out.extend(d.id.to_le_bytes());
    }
    if version >= VERSION_DATA {
        out.extend((data.len() as u32).to_le_bytes());
        for (id, v) in data {
            out.extend(id.to_le_bytes());
            out.extend(v.to_le_bytes());
        }
    }
    if version == VERSION_LOC {
        out.extend((locs.len() as u32).to_le_bytes());
        for (id, loc) in locs {
            out.extend(id.to_le_bytes());
            push_str(&mut out, &loc.dim);
            match loc.space {
                Some(space_id) => {
                    out.push(1);
                    out.extend(space_id.to_le_bytes());
                }
                None => out.push(0),
            }
            push_str(&mut out, &loc.frame);
        }
    }
    out
}

type Decoded = (
    Vec<ItemDrop>,
    u64,
    BTreeMap<u64, u32>,
    BTreeMap<u64, DropLocation>,
);

pub(crate) fn decode(bytes: &[u8]) -> Result<Decoded, DecodeError> {
    let word = |at: usize| -> Result<[u8; 4], DecodeError> {
        bytes
            .get(at..at + 4)
            .and_then(|s| s.try_into().ok())
            .ok_or(DecodeError("掉落物存档太短"))
    };
    let version = u32::from_le_bytes(word(0)?);
    if !matches!(version, VERSION | VERSION_DATA | VERSION_LOC) {
        return Err(DecodeError("掉落物存档版本不认识"));
    }
    let n = u32::from_le_bytes(word(4)?) as usize;
    let next = u64::from_le_bytes(
        bytes
            .get(8..16)
            .and_then(|s| s.try_into().ok())
            .ok_or(DecodeError("掉落物存档太短"))?,
    );
    let body = n
        .checked_mul(RECORD)
        .and_then(|v| v.checked_add(16))
        .ok_or(DecodeError("掉落物存档长度不对"))?;
    if bytes.len() < body || (version == VERSION && bytes.len() != body) {
        return Err(DecodeError("掉落物存档长度不对"));
    }
    let f = |at: usize| f32::from_le_bytes(word(at).unwrap_or([0; 4]));
    let u = |at: usize| u32::from_le_bytes(word(at).unwrap_or([0; 4]));
    let mut list = Vec::with_capacity(n);
    for i in 0..n {
        let b = 16 + i * RECORD;
        let id = u64::from_le_bytes(bytes[b + 40..b + 48].try_into().unwrap());
        list.push(ItemDrop {
            id,
            pos: [f(b), f(b + 4), f(b + 8)],
            vel: [f(b + 12), f(b + 16), f(b + 20)],
            item: u(b + 24),
            count: u(b + 28),
            age: f(b + 32),
            delay: f(b + 36),
        });
    }
    let mut data = BTreeMap::new();
    let mut cursor = body;
    if version >= VERSION_DATA {
        let m = u32::from_le_bytes(word(cursor)?) as usize;
        cursor += 4;
        if version == VERSION_DATA && (m == 0 || bytes.len() != cursor + m * 12) {
            return Err(DecodeError("掉落物数据表长度不对"));
        }
        let end = cursor
            .checked_add(m.checked_mul(12).ok_or(DecodeError("掉落物数据表太长"))?)
            .ok_or(DecodeError("掉落物数据表太长"))?;
        if bytes.len() < end {
            return Err(DecodeError("掉落物数据表长度不对"));
        }
        for i in 0..m {
            let at = cursor + i * 12;
            let id = u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap());
            let v = u32::from_le_bytes(bytes[at + 8..at + 12].try_into().unwrap());
            if v == 0 || !list.iter().any(|d| d.id == id) || data.insert(id, v).is_some() {
                return Err(DecodeError("掉落物数据表条目非法"));
            }
        }
        cursor = end;
    }
    let mut locs = BTreeMap::new();
    if version == VERSION_LOC {
        let m = u32::from_le_bytes(word(cursor)?) as usize;
        cursor += 4;
        for _ in 0..m {
            let id_raw = bytes
                .get(cursor..cursor + 8)
                .and_then(|s| s.try_into().ok())
                .ok_or(DecodeError("掉落物位置表太短"))?;
            let id = u64::from_le_bytes(id_raw);
            cursor += 8;
            let dim = read_str(bytes, &mut cursor)?.to_owned();
            let has_space = *bytes.get(cursor).ok_or(DecodeError("掉落物位置表太短"))?;
            cursor += 1;
            let space = match has_space {
                0 => None,
                1 => {
                    let s_raw = bytes
                        .get(cursor..cursor + 4)
                        .and_then(|s| s.try_into().ok())
                        .ok_or(DecodeError("掉落物位置表太短"))?;
                    cursor += 4;
                    Some(u32::from_le_bytes(s_raw))
                }
                _ => return Err(DecodeError("掉落物空间标记非法")),
            };
            let frame = read_str(bytes, &mut cursor)?.to_owned();
            if dim.is_empty()
                || frame.is_empty()
                || !list.iter().any(|d| d.id == id)
                || locs
                    .insert(id, DropLocation::with_frame(dim, space, frame))
                    .is_some()
            {
                return Err(DecodeError("掉落物位置表条目非法"));
            }
        }
        if cursor != bytes.len() {
            return Err(DecodeError("掉落物存档长度不对"));
        }
    }
    Ok((list, next, data, locs))
}
