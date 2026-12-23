//! 区域文件：8×8×8 个区块一个文件。
//!
//! - v1（旧格式，只读兼容）：`MWRG` + 版本 1 + 条目列表 + 末尾 4 字节 FNV-1a。
//! - v2（新格式，默认写入）：见 [`crate::region_v2`]，带尾部索引目录与 64 位分块校验和。

use crate::error::SaveError;
use mw_world::ChunkPos;
use std::collections::BTreeMap;

/// 区域边长（区块）。
pub const REGION_SIZE: i32 = 8;
pub(crate) const MAGIC: &[u8; 4] = b"MWRG";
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
    crate::checksum::fnv1a_32(bytes)
}

/// 编码为旧格式 v1（供旧布局存档回归与升级测试使用）。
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

/// 编码为新格式 v2 基础区域（带索引目录与 64 位分块校验和）。
pub fn encode_v2(entries: &Entries) -> Vec<u8> {
    crate::region_v2::encode_base(entries)
}

/// 解码区域文件，同时支持 v1（FNV-1a）与 v2（Fast64 索引目录）。
pub fn decode(bytes: &[u8]) -> Result<Entries, SaveError> {
    let bad = |what: &str| SaveError::Corrupt(format!("区域文件：{what}"));
    if bytes.len() < 8 || &bytes[..4] != MAGIC {
        return Err(bad("文件头不对"));
    }
    let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if version == crate::region_v2::REGION_V2_VERSION {
        return crate::region_v2::decode_strict(bytes).map(|(e, _)| e);
    }
    if version > crate::region_v2::REGION_V2_VERSION {
        return Err(SaveError::Version(version));
    }
    if version == 0 {
        return Err(bad("版本无效"));
    }
    if bytes.len() < 16 {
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

/// 合并基础区域与按时间升序排列的增量补丁列表（双读 v1/v2）。
pub fn decode_chain(base: Option<&[u8]>, deltas: &[&[u8]]) -> Result<Entries, SaveError> {
    let mut entries = match base {
        Some(b) => decode(b)?,
        None => Entries::new(),
    };
    for d in deltas {
        entries.extend(decode(d)?);
    }
    Ok(entries)
}
