//! 掉落物的存档编码：版本、个数、下一个编号，然后每个掉落物一条定长记录。

use crate::drops::ItemDrop;

const VERSION: u32 = 1;
const RECORD: usize = 4 * 3 + 4 * 3 + 4 + 4 + 4 + 4 + 8;

/// 存档读不出来的原因。
#[derive(Debug, PartialEq, Eq)]
pub struct DecodeError(pub &'static str);

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

pub(crate) fn encode(list: &[ItemDrop], next: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(16 + list.len() * RECORD);
    out.extend(VERSION.to_le_bytes());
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
    out
}

pub(crate) fn decode(bytes: &[u8]) -> Result<(Vec<ItemDrop>, u64), DecodeError> {
    let word = |at: usize| -> Result<[u8; 4], DecodeError> {
        bytes
            .get(at..at + 4)
            .and_then(|s| s.try_into().ok())
            .ok_or(DecodeError("掉落物存档太短"))
    };
    if u32::from_le_bytes(word(0)?) != VERSION {
        return Err(DecodeError("掉落物存档版本不认识"));
    }
    let n = u32::from_le_bytes(word(4)?) as usize;
    let next = u64::from_le_bytes(
        bytes
            .get(8..16)
            .and_then(|s| s.try_into().ok())
            .ok_or(DecodeError("掉落物存档太短"))?,
    );
    if bytes.len() != 16 + n * RECORD {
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
    Ok((list, next))
}
