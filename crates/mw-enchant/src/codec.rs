//! `ench.v1` 稳定二进制编解码。
//!
//! 布局（小端）：
//! - `version: u8`（当前为 `1`）
//! - `imprints_used: u8`（`0..=2`）
//! - 版本 `1`：
//!   - `entry_count: u16`
//!   - 对每条词条（按 `id` 严格升序）：`id_len: u16`、`id_utf8`、`level: u8`
//! - 版本 `> 1`：
//!   - 其余字节原样保留在 [`EnchantData::trailing`]，重编码逐字节无损往返。

use crate::types::{EnchantData, EnchantEntry, EnchantError, ENCH_VERSION, MAX_IMPRINTS};

const MAX_ENCODED_BYTES: usize = 4096;
const MAX_ENTRIES: usize = 64;

/// 把 [`EnchantData`] 编码为 `ench.v1` 规范字节（相同词条集合产出完全相同的字节，利于去重）。
pub fn encode_ench(data: &EnchantData) -> Result<Vec<u8>, EnchantError> {
    if data.version == 0 {
        return Err(EnchantError::MalformedEncoding("版本号不能为 0"));
    }
    if data.version > ENCH_VERSION {
        let mut out = Vec::with_capacity(2 + data.trailing.len());
        out.push(data.version);
        out.push(data.imprints_used);
        out.extend_from_slice(&data.trailing);
        if out.len() > MAX_ENCODED_BYTES {
            return Err(EnchantError::MalformedEncoding("高版本数据超限"));
        }
        return Ok(out);
    }
    if data.imprints_used > MAX_IMPRINTS {
        return Err(EnchantError::ImprintLimitReached);
    }
    let mut entries = data.entries.clone();
    entries.sort_by(|a, b| a.id.cmp(&b.id));
    if let Some(pair) = entries.windows(2).find(|w| w[0].id == w[1].id) {
        return Err(EnchantError::DuplicateEntry(pair[1].id.clone()));
    }
    if entries.len() > MAX_ENTRIES {
        return Err(EnchantError::MalformedEncoding("词条数量超限"));
    }
    let mut out = Vec::with_capacity(4 + entries.len() * 16);
    out.push(ENCH_VERSION);
    out.push(data.imprints_used);
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    for entry in &entries {
        if entry.id.is_empty() || entry.id.len() > u16::MAX as usize {
            return Err(EnchantError::MalformedEncoding("词条 ID 长度无效"));
        }
        out.extend_from_slice(&(entry.id.len() as u16).to_le_bytes());
        out.extend_from_slice(entry.id.as_bytes());
        out.push(entry.level);
    }
    if out.len() > MAX_ENCODED_BYTES {
        return Err(EnchantError::MalformedEncoding("编码字节超限"));
    }
    Ok(out)
}

/// 从 `ench.v1` 字节解码 [`EnchantData`]。未知词条 ID 与高版本尾字节均原样保留。
pub fn decode_ench(bytes: &[u8]) -> Result<EnchantData, EnchantError> {
    if bytes.len() < 2 || bytes.len() > MAX_ENCODED_BYTES {
        return Err(EnchantError::MalformedEncoding("长度越界"));
    }
    let version = bytes[0];
    let imprints_used = bytes[1];
    if version == 0 {
        return Err(EnchantError::MalformedEncoding("版本号不能为 0"));
    }
    if version > ENCH_VERSION {
        return Ok(EnchantData {
            version,
            imprints_used,
            entries: Vec::new(),
            trailing: bytes[2..].to_vec(),
        });
    }
    if imprints_used > MAX_IMPRINTS {
        return Err(EnchantError::ImprintLimitReached);
    }
    if bytes.len() < 4 {
        return Err(EnchantError::MalformedEncoding("缺少词条计数"));
    }
    let count = u16::from_le_bytes([bytes[2], bytes[3]]) as usize;
    if count > MAX_ENTRIES {
        return Err(EnchantError::MalformedEncoding("词条数量超限"));
    }
    let mut pos = 4usize;
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        if pos + 2 > bytes.len() {
            return Err(EnchantError::MalformedEncoding("词条 ID 长度截断"));
        }
        let id_len = u16::from_le_bytes([bytes[pos], bytes[pos + 1]]) as usize;
        pos += 2;
        if id_len == 0 || pos + id_len + 1 > bytes.len() {
            return Err(EnchantError::MalformedEncoding("词条内容截断"));
        }
        let id = std::str::from_utf8(&bytes[pos..pos + id_len])
            .map_err(|_| EnchantError::MalformedEncoding("词条 ID 非法 UTF-8"))?
            .to_owned();
        pos += id_len;
        let level = bytes[pos];
        pos += 1;
        if entries
            .last()
            .is_some_and(|last: &EnchantEntry| last.id >= id)
        {
            return Err(EnchantError::MalformedEncoding("词条未按 ID 严格升序排列"));
        }
        entries.push(EnchantEntry { id, level });
    }
    if pos != bytes.len() {
        return Err(EnchantError::MalformedEncoding("存在多余尾字节"));
    }
    Ok(EnchantData {
        version,
        imprints_used,
        entries,
        trailing: Vec::new(),
    })
}
