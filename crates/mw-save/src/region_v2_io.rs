//! 区域文件 v2 的解码、尾部恢复、单文件增量追加/压紧与按坐标二分查找。

use crate::checksum::{fast_checksum64, ChecksumAlgo};
use crate::error::SaveError;
use crate::region::{Entries, MAGIC};
use crate::region_v2::{
    bad, encode_base, i32_at, needs_compaction, u32_at, u64_at, write_dir_and_footer, write_record,
    DirEntry, RegionV2Meta, DIR_HEADER_LEN, DIR_MAGIC, ENTRY_LEN, FOOTER_MAGIC, HEADER_LEN,
    KIND_BASE, KIND_DELTA, MIN_V2_LEN, REC_HEADER_LEN, REGION_V2_VERSION, TRAILER_LEN,
};
use mw_world::ChunkPos;
use std::collections::BTreeMap;

fn parse_frame(bytes: &[u8], end: usize) -> Result<(Vec<DirEntry>, RegionV2Meta), SaveError> {
    let view = bytes.get(..end).ok_or_else(|| bad("越界"))?;
    if view.len() < MIN_V2_LEN || &view[..4] != MAGIC || u32_at(view, 4)? != REGION_V2_VERSION {
        return Err(bad("文件头不对"));
    }
    let tr = view.len() - TRAILER_LEN;
    if &view[tr + 8..tr + 12] != FOOTER_MAGIC {
        return Err(bad("文件尾魔数不对"));
    }
    let dir_offset = u64_at(view, tr)? as usize;
    let footer_sum = u64_at(view, tr + 12)?;
    if dir_offset < HEADER_LEN || dir_offset + DIR_HEADER_LEN > tr {
        return Err(bad("目录偏移越界"));
    }
    if &view[dir_offset..dir_offset + 4] != DIR_MAGIC {
        return Err(bad("目录魔数不对"));
    }
    if fast_checksum64(&view[dir_offset..tr + 12]) != footer_sum {
        return Err(bad("目录校验不符"));
    }
    let kind = view[dir_offset + 4];
    if kind != KIND_BASE && kind != KIND_DELTA {
        return Err(bad("区域类型无效"));
    }
    let algo_id = view[dir_offset + 5];
    if algo_id != ChecksumAlgo::Fast64.id() {
        return Err(SaveError::Version(u32::from(algo_id)));
    }
    let entry_count = u32_at(view, dir_offset + 8)? as usize;
    let live_bytes = u64_at(view, dir_offset + 12)?;
    let append_count = u32_at(view, dir_offset + 20)?;
    let expected_end = dir_offset
        .checked_add(DIR_HEADER_LEN)
        .and_then(|v| v.checked_add(entry_count.checked_mul(ENTRY_LEN)?))
        .ok_or_else(|| bad("目录长度溢出"))?;
    if expected_end != tr {
        return Err(bad("目录长度不符"));
    }
    let mut index = Vec::with_capacity(entry_count);
    let mut sum_live = 0u64;
    let mut prev: Option<ChunkPos> = None;
    for i in 0..entry_count {
        let at = dir_offset + DIR_HEADER_LEN + i * ENTRY_LEN;
        let pos = ChunkPos::new(
            i32_at(view, at)?,
            i32_at(view, at + 4)?,
            i32_at(view, at + 8)?,
        );
        if prev.is_some_and(|p| (p.x, p.y, p.z) >= (pos.x, pos.y, pos.z)) {
            return Err(bad("区块重复或未排序"));
        }
        prev = Some(pos);
        let offset = u64_at(view, at + 12)?;
        let len = u32_at(view, at + 20)?;
        let sum = u64_at(view, at + 24)?;
        let off = offset as usize;
        let data_end = off
            .checked_add(len as usize)
            .ok_or_else(|| bad("数据越界"))?;
        if off < HEADER_LEN + REC_HEADER_LEN || data_end > dir_offset {
            return Err(bad("记录偏移越界"));
        }
        let rh = off - REC_HEADER_LEN;
        if i32_at(view, rh)? != pos.x
            || i32_at(view, rh + 4)? != pos.y
            || i32_at(view, rh + 8)? != pos.z
            || u32_at(view, rh + 12)? != len
        {
            return Err(bad("记录头与索引不符"));
        }
        if fast_checksum64(&view[off..data_end]) != sum {
            return Err(bad("区块数据校验不符"));
        }
        sum_live = sum_live.saturating_add(u64::from(len));
        index.push(DirEntry {
            pos,
            offset,
            len,
            sum,
        });
    }
    if sum_live != live_bytes {
        return Err(bad("存活字节统计不符"));
    }
    let min_records = (entry_count as u64)
        .saturating_mul(REC_HEADER_LEN as u64)
        .saturating_add(live_bytes);
    let dead_bytes = (dir_offset.saturating_sub(HEADER_LEN) as u64).saturating_sub(min_records);
    Ok((
        index,
        RegionV2Meta {
            kind,
            entry_count: entry_count as u32,
            live_bytes,
            append_count,
            dead_bytes,
            valid_len: end,
        },
    ))
}

fn materialize(bytes: &[u8], index: &[DirEntry]) -> Entries {
    let mut entries = Entries::new();
    for e in index {
        let start = e.offset as usize;
        entries.insert(e.pos, bytes[start..start + e.len as usize].to_vec());
    }
    entries
}

/// 严格解码 v2 区域文件（拒绝任何截断、半截尾或校验位翻转）。
pub fn decode_strict(bytes: &[u8]) -> Result<(Entries, RegionV2Meta), SaveError> {
    let (index, meta) = parse_frame(bytes, bytes.len())?;
    Ok((materialize(bytes, &index), meta))
}

/// 解码并支持恢复截断追加尾或半截文件尾：回退到文件内最后一个完整校验帧。
/// 若整个文件无任何完整有效帧（例如首帧被破坏），仍返回错误。
pub fn decode_recover(bytes: &[u8]) -> Result<(Entries, RegionV2Meta, bool), SaveError> {
    if let Ok((entries, meta)) = decode_strict(bytes) {
        return Ok((entries, meta, false));
    }
    if bytes.len() < MIN_V2_LEN || &bytes[..4] != MAGIC || u32_at(bytes, 4)? != REGION_V2_VERSION {
        return Err(bad("文件头不对"));
    }
    let mut search_end = bytes.len();
    while search_end >= MIN_V2_LEN {
        let Some(rel) = bytes[..search_end]
            .windows(4)
            .rposition(|w| w == FOOTER_MAGIC)
        else {
            break;
        };
        let end = rel + 12;
        if end >= MIN_V2_LEN && end < bytes.len() {
            if let Ok((index, meta)) = parse_frame(bytes, end) {
                return Ok((materialize(bytes, &index), meta, true));
            }
        }
        search_end = rel;
    }
    Err(bad("未找到完整校验帧"))
}

/// 在单文件 v2 区域上执行增量追加；若超过压紧阈值或源为 v1 则返回压紧后的完整 v2 文件。
/// 返回 `(新文件字节, 是否触发了压紧)`。
pub fn append_or_compact(existing: &[u8], updates: &Entries) -> Result<(Vec<u8>, bool), SaveError> {
    if existing.len() >= 8 && &existing[..4] == MAGIC && u32_at(existing, 4)? == REGION_V2_VERSION {
        let (index, meta, recovered) = match parse_frame(existing, existing.len()) {
            Ok((i, m)) => (i, m, false),
            Err(_) => {
                let (entries, mut m, rec) = decode_recover(existing)?;
                m.valid_len = entries.len();
                let mut merged = entries;
                for (&pos, data) in updates {
                    merged.insert(pos, data.clone());
                }
                let _ = (m, rec);
                return Ok((encode_base(&merged), true));
            }
        };
        if !recovered && !needs_compaction(&meta) {
            let mut out = existing.to_vec();
            let mut by_pos: BTreeMap<ChunkPos, DirEntry> =
                index.into_iter().map(|e| (e.pos, e)).collect();
            for (&pos, data) in updates {
                by_pos.insert(pos, write_record(&mut out, pos, data));
            }
            let mut next_index: Vec<DirEntry> = by_pos.into_values().collect();
            write_dir_and_footer(&mut out, meta.kind, meta.append_count + 1, &mut next_index);
            return Ok((out, false));
        }
        let mut merged = materialize(existing, &index);
        for (&pos, data) in updates {
            merged.insert(pos, data.clone());
        }
        return Ok((encode_base(&merged), true));
    }
    let mut merged = crate::region::decode(existing)?;
    for (&pos, data) in updates {
        merged.insert(pos, data.clone());
    }
    Ok((encode_base(&merged), true))
}

/// O(log N) 按坐标读取单个区块载荷并校验该条目的 Fast64 校验和（仅 v2）。
pub fn get_chunk_bytes(bytes: &[u8], pos: ChunkPos) -> Result<Option<Vec<u8>>, SaveError> {
    if bytes.len() < MIN_V2_LEN || &bytes[..4] != MAGIC || u32_at(bytes, 4)? != REGION_V2_VERSION {
        return Err(bad("文件头不对"));
    }
    let tr = bytes.len() - TRAILER_LEN;
    if &bytes[tr + 8..tr + 12] != FOOTER_MAGIC {
        return Err(bad("文件尾魔数不对"));
    }
    let dir_offset = u64_at(bytes, tr)? as usize;
    let footer_sum = u64_at(bytes, tr + 12)?;
    if dir_offset < HEADER_LEN || dir_offset + DIR_HEADER_LEN > tr {
        return Err(bad("目录偏移越界"));
    }
    if &bytes[dir_offset..dir_offset + 4] != DIR_MAGIC {
        return Err(bad("目录魔数不对"));
    }
    if fast_checksum64(&bytes[dir_offset..tr + 12]) != footer_sum {
        return Err(bad("目录校验不符"));
    }
    let count = u32_at(bytes, dir_offset + 8)? as usize;
    if dir_offset + DIR_HEADER_LEN + count * ENTRY_LEN != tr {
        return Err(bad("目录长度不符"));
    }
    let target = (pos.x, pos.y, pos.z);
    let (mut lo, mut hi) = (0usize, count);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let at = dir_offset + DIR_HEADER_LEN + mid * ENTRY_LEN;
        let key = (
            i32_at(bytes, at)?,
            i32_at(bytes, at + 4)?,
            i32_at(bytes, at + 8)?,
        );
        match key.cmp(&target) {
            std::cmp::Ordering::Less => lo = mid + 1,
            std::cmp::Ordering::Greater => hi = mid,
            std::cmp::Ordering::Equal => {
                let offset = u64_at(bytes, at + 12)? as usize;
                let len = u32_at(bytes, at + 20)? as usize;
                let sum = u64_at(bytes, at + 24)?;
                let end = offset.checked_add(len).ok_or_else(|| bad("数据越界"))?;
                if offset < HEADER_LEN + REC_HEADER_LEN || end > dir_offset {
                    return Err(bad("记录偏移越界"));
                }
                let data = &bytes[offset..end];
                if fast_checksum64(data) != sum {
                    return Err(bad("区块数据校验不符"));
                }
                return Ok(Some(data.to_vec()));
            }
        }
    }
    Ok(None)
}
