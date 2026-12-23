//! 区域文件 v2 格式：带尾部索引目录与 64 位分块校验和，支持增量追加、自动压紧与尾部恢复。
//!
//! 布局：
//! - 文件头（8 字节）：`MWRG` + 版本（坐标 32 位时为 `2u32`，64 位时为 `3u32`）小端；
//! - 记录流（从偏移 8 起追加）：每条 `x y z len data`（坐标定长，见 [`mw_coord::put_fixed`]；后接区块载荷）；
//! - 索引目录：`MRD2` + `kind(u8)` + `algo(u8)` + `reserved(u16)` + `entry_count(u32)`
//!   + `live_bytes(u64)` + `append_count(u32)` + 升序条目表（每条定长：`x y z offset len sum`）；
//! - 文件尾（20 字节）：`dir_offset(u64)` + `MRF2` + `footer_sum(u64)`，覆盖 `MRD2..footer_sum`。

use crate::checksum::{fast_checksum64, ChecksumAlgo};
use crate::error::SaveError;
use crate::region::{Entries, MAGIC};
use mw_world::ChunkPos;

pub use crate::region_v2_io::{append_or_compact, decode_recover, decode_strict, get_chunk_bytes};

/// 区域 v2 格式版本号。
pub const REGION_V2_VERSION: u32 = if mw_coord::WIDE { 3 } else { 2 };
/// 单个区域连续增量追加达到该次数后自动压紧。
pub const COMPACT_APPENDS: u32 = 8;
/// 死字节或增量字节触发自动压紧的最小字节阈值（16 KiB）。
pub const COMPACT_MIN_DEAD_BYTES: u64 = 16 * 1024;

/// 完整基础区域（包含该区域全部存活区块）。
pub const KIND_BASE: u8 = 0;
/// 增量补丁区域（仅包含本代改动的区块）。
pub const KIND_DELTA: u8 = 1;

pub(crate) const HEADER_LEN: usize = 8;
pub(crate) const POS_LEN: usize = 3 * mw_coord::LEN;
pub(crate) const REC_HEADER_LEN: usize = POS_LEN + 4;
pub(crate) const DIR_MAGIC: &[u8; 4] = b"MRD2";
pub(crate) const DIR_HEADER_LEN: usize = 24;
pub(crate) const ENTRY_LEN: usize = POS_LEN + 20;
pub(crate) const FOOTER_MAGIC: &[u8; 4] = b"MRF2";
pub(crate) const TRAILER_LEN: usize = 20;
pub(crate) const MIN_V2_LEN: usize = HEADER_LEN + DIR_HEADER_LEN + TRAILER_LEN;

/// v2 区域文件元数据（用于压紧判定与体检）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionV2Meta {
    /// 0 = 基础区域，1 = 增量补丁。
    pub kind: u8,
    /// 存活区块数量。
    pub entry_count: u32,
    /// 存活区块载荷字节总和。
    pub live_bytes: u64,
    /// 自上次压紧以来的追加次数。
    pub append_count: u32,
    /// 死字节估算（旧版本记录与旧目录占据的字节）。
    pub dead_bytes: u64,
    /// 有效帧结束位置（截断恢复时小于原文件长度）。
    pub valid_len: usize,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DirEntry {
    pub(crate) pos: ChunkPos,
    pub(crate) offset: u64,
    pub(crate) len: u32,
    pub(crate) sum: u64,
}

pub(crate) fn bad(what: &str) -> SaveError {
    SaveError::Corrupt(format!("区域文件 v2：{what}"))
}

pub(crate) fn u32_at(b: &[u8], at: usize) -> Result<u32, SaveError> {
    let s = b.get(at..at + 4).ok_or_else(|| bad("提前结束"))?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

pub(crate) fn pos_at(b: &[u8], at: usize) -> Result<ChunkPos, SaveError> {
    let [x, y, z] = mw_coord::fixed_at(b, at).ok_or_else(|| bad("提前结束"))?;
    Ok(ChunkPos::new(x, y, z))
}

pub(crate) fn u64_at(b: &[u8], at: usize) -> Result<u64, SaveError> {
    let s = b.get(at..at + 8).ok_or_else(|| bad("提前结束"))?;
    Ok(u64::from_le_bytes([
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
    ]))
}

/// 判断给定增量是否应继续写成 delta（否则直接压紧为完整基础文件）。
pub fn should_use_delta(
    base_len: u64,
    delta_count: usize,
    delta_bytes: u64,
    new_delta_len: usize,
) -> bool {
    if base_len == 0 || delta_count as u32 + 1 >= COMPACT_APPENDS {
        return false;
    }
    if (new_delta_len as u64).saturating_mul(2) >= base_len {
        return false;
    }
    let projected = delta_bytes.saturating_add(new_delta_len as u64);
    !(projected >= COMPACT_MIN_DEAD_BYTES && projected.saturating_mul(2) >= base_len)
}

/// 按 v2 元数据判断单文件是否需要压紧。
pub fn needs_compaction(meta: &RegionV2Meta) -> bool {
    meta.append_count >= COMPACT_APPENDS
        || (meta.dead_bytes >= COMPACT_MIN_DEAD_BYTES
            && meta.dead_bytes.saturating_mul(2) >= meta.live_bytes)
}

pub(crate) fn write_record(out: &mut Vec<u8>, pos: ChunkPos, data: &[u8]) -> DirEntry {
    mw_coord::put_fixed(out, [pos.x, pos.y, pos.z]);
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    let offset = out.len() as u64;
    out.extend_from_slice(data);
    DirEntry {
        pos,
        offset,
        len: data.len() as u32,
        sum: fast_checksum64(data),
    }
}

pub(crate) fn write_dir_and_footer(
    out: &mut Vec<u8>,
    kind: u8,
    append_count: u32,
    index: &mut [DirEntry],
) {
    index.sort_by_key(|e| (e.pos.x, e.pos.y, e.pos.z));
    let live_bytes: u64 = index.iter().map(|e| u64::from(e.len)).sum();
    let dir_offset = out.len();
    out.extend_from_slice(DIR_MAGIC);
    out.push(kind);
    out.push(ChecksumAlgo::Fast64.id());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(index.len() as u32).to_le_bytes());
    out.extend_from_slice(&live_bytes.to_le_bytes());
    out.extend_from_slice(&append_count.to_le_bytes());
    for e in index.iter() {
        mw_coord::put_fixed(out, [e.pos.x, e.pos.y, e.pos.z]);
        out.extend_from_slice(&e.offset.to_le_bytes());
        out.extend_from_slice(&e.len.to_le_bytes());
        out.extend_from_slice(&e.sum.to_le_bytes());
    }
    out.extend_from_slice(&(dir_offset as u64).to_le_bytes());
    out.extend_from_slice(FOOTER_MAGIC);
    let sum = fast_checksum64(&out[dir_offset..]);
    out.extend_from_slice(&sum.to_le_bytes());
}

fn encode_with_kind(entries: &Entries, kind: u8) -> Vec<u8> {
    let payload: usize = entries.values().map(|v| REC_HEADER_LEN + v.len()).sum();
    let cap = HEADER_LEN + payload + DIR_HEADER_LEN + entries.len() * ENTRY_LEN + TRAILER_LEN;
    let mut out = Vec::with_capacity(cap);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&REGION_V2_VERSION.to_le_bytes());
    let mut index = Vec::with_capacity(entries.len());
    for (&pos, data) in entries {
        index.push(write_record(&mut out, pos, data));
    }
    write_dir_and_footer(&mut out, kind, 1, &mut index);
    out
}

/// 编码完整基础 v2 区域文件（带索引与 Fast64 校验和）。
pub fn encode_base(entries: &Entries) -> Vec<u8> {
    encode_with_kind(entries, KIND_BASE)
}

/// 编码增量补丁 v2 区域文件（仅含本代改动的区块）。
pub fn encode_delta(updates: &Entries) -> Vec<u8> {
    encode_with_kind(updates, KIND_DELTA)
}
