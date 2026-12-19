//! 区域文件：8×8×8 个区块一个文件，整体读写。文件头 `MWRG` + 版本，
//! 之后是若干条 `x y z 长度 数据`，末尾 4 字节校验。

use crate::error::SaveError;
use mw_world::ChunkPos;
use std::collections::BTreeMap;

/// 区域边长（区块）。
pub const REGION_SIZE: i32 = 8;
const MAGIC: &[u8; 4] = b"MWRG";
const VERSION: u32 = 1;

pub type RegionPos = [i32; 3];
pub type Entries = BTreeMap<ChunkPos, Vec<u8>>;

pub fn region_of(p: ChunkPos) -> RegionPos {
    [p.x, p.y, p.z].map(|v| v.div_euclid(REGION_SIZE))
}

pub fn file_name(r: RegionPos) -> String {
    format!("r.{}.{}.{}.mwr", r[0], r[1], r[2])
}

pub(crate) fn checksum(bytes: &[u8]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for &b in bytes {
        h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
    }
    h
}

pub fn encode(entries: &Entries) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for (p, data) in entries {
        for v in [p.x, p.y, p.z] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(data);
    }
    let sum = checksum(&out);
    out.extend_from_slice(&sum.to_le_bytes());
    out
}

pub fn decode(bytes: &[u8]) -> Result<Entries, SaveError> {
    let bad = |what: &str| SaveError::Corrupt(format!("区域文件：{what}"));
    if bytes.len() < 16 || &bytes[..4] != MAGIC {
        return Err(bad("文件头不对"));
    }
    let (body, tail) = bytes.split_at(bytes.len() - 4);
    if checksum(body).to_le_bytes() != tail {
        return Err(bad("校验不符"));
    }
    let word = |at: usize| -> Result<[u8; 4], SaveError> {
        body.get(at..at + 4)
            .map(|s| [s[0], s[1], s[2], s[3]])
            .ok_or_else(|| bad("提前结束"))
    };
    let version = u32::from_le_bytes(word(4)?);
    if version == 0 {
        return Err(bad("版本无效"));
    }
    if version > VERSION {
        return Err(SaveError::Version(version));
    }
    let count = u32::from_le_bytes(word(8)?) as usize;
    let (mut at, mut entries) = (12, Entries::new());
    for _ in 0..count {
        let c = |i: usize| -> Result<i32, SaveError> { Ok(i32::from_le_bytes(word(at + 4 * i)?)) };
        let pos = ChunkPos::new(c(0)?, c(1)?, c(2)?);
        let len = u32::from_le_bytes(word(at + 12)?) as usize;
        at += 16;
        let end = at.checked_add(len).ok_or_else(|| bad("数据越界"))?;
        let data = body.get(at..end).ok_or_else(|| bad("数据越界"))?;
        if entries.insert(pos, data.to_vec()).is_some() {
            return Err(bad("区块重复"));
        }
        at = end;
    }
    if at != body.len() {
        return Err(bad("末尾有多余数据"));
    }
    Ok(entries)
}
