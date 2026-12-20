//! 掉落物的存档编码：版本、个数、下一个编号，然后每个掉落物一条定长记录。
//!
//! 版本 1 只有上述内容。版本 2 在末尾追加数据表：个数 u32，然后每条（掉落物编号 u64，数据号 u32）。
//! 没有任何掉落物带数据时仍写版本 1，字节与旧版相同。

use crate::drops::ItemDrop;
use std::collections::BTreeMap;

const VERSION: u32 = 1;
const VERSION_DATA: u32 = 2;
const RECORD: usize = 4 * 3 + 4 * 3 + 4 + 4 + 4 + 4 + 8;

/// 存档读不出来的原因。
#[derive(Debug, PartialEq, Eq)]
pub struct DecodeError(pub &'static str);

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

pub(crate) fn encode(list: &[ItemDrop], next: u64, data: &BTreeMap<u64, u32>) -> Vec<u8> {
    let mut out = Vec::with_capacity(16 + list.len() * RECORD);
    out.extend(
        if data.is_empty() {
            VERSION
        } else {
            VERSION_DATA
        }
        .to_le_bytes(),
    );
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
    if !data.is_empty() {
        out.extend((data.len() as u32).to_le_bytes());
        for (id, v) in data {
            out.extend(id.to_le_bytes());
            out.extend(v.to_le_bytes());
        }
    }
    out
}

type Decoded = (Vec<ItemDrop>, u64, BTreeMap<u64, u32>);

pub(crate) fn decode(bytes: &[u8]) -> Result<Decoded, DecodeError> {
    let word = |at: usize| -> Result<[u8; 4], DecodeError> {
        bytes
            .get(at..at + 4)
            .and_then(|s| s.try_into().ok())
            .ok_or(DecodeError("掉落物存档太短"))
    };
    let version = u32::from_le_bytes(word(0)?);
    if version != VERSION && version != VERSION_DATA {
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
    if version == VERSION_DATA {
        let m = u32::from_le_bytes(word(body)?) as usize;
        if m == 0 || bytes.len() != body + 4 + m * 12 {
            return Err(DecodeError("掉落物数据表长度不对"));
        }
        for i in 0..m {
            let at = body + 4 + i * 12;
            let id = u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap());
            let v = u32::from_le_bytes(bytes[at + 8..at + 12].try_into().unwrap());
            if v == 0 || !list.iter().any(|d| d.id == id) || data.insert(id, v).is_some() {
                return Err(DecodeError("掉落物数据表条目非法"));
            }
        }
    }
    Ok((list, next, data))
}
