//! 掉落物扩展线载荷编解码：携带稳定空间归属、参考系、局部坐标与权威采样时刻。
//!
//! 旧版载荷严格为 8 字节 `[item_slot: u32, count: u32]`（普通世界默认位置）。
//! 扩展载荷以格式标签 [`DROP_PAYLOAD_V2`]（`2`）开头，总长恒大于 8 字节，与旧版无歧义共存：
//! `[tag=2][item_slot: u32][count: u32][dim: bytes][space_tag: 0|1][space_id?: varint u32]`
//! `[frame: bytes][local_pos_mm: 3×coords][time_ms: varint u64][version: varint u64]`。
//! 其中 `dim` / `space_id` / `time_ms` / `version` 与 `presence` 线协议约定保持一致。

use crate::{
    codec::{bytes, coords, put, Input},
    decode_drop_payload, encode_drop_payload, DropPayload, WireError,
};

/// 扩展掉落物线载荷的格式标签（与 8 字节旧载荷按长度和首字节严格区分）。
pub const DROP_PAYLOAD_V2: u8 = 2;

/// 普通世界默认维度标识（与 `DimensionId::main()` 和 `mw_drops::DEFAULT_DIM` 一致）。
pub const DROP_DEFAULT_DIM: &str = "base:overworld";

/// 普通世界默认参考系标识（与 `mw_drops::DEFAULT_FRAME` 一致）。
pub const DROP_DEFAULT_FRAME: &str = "base:world";

/// 携带空间归属、局部坐标与权威采样时刻的掉落物实体载荷。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropMeta {
    /// 对应当前物品名称表中的槽位下标。
    pub item_slot: u32,
    /// 掉落物堆叠数量，必须大于 `0`。
    pub count: u32,
    /// 所属维度标识（例如 `"base:overworld"`）；`space_id` 仅在 `dim` 内唯一。
    pub dim: String,
    /// 所属附着空间编号；`None` 表示普通世界外层空间。
    pub space_id: Option<u32>,
    /// 所属参考系标识（例如 `"base:world"` 或 `"space:7"`）。
    pub frame: String,
    /// 掉落物在所属参考系内的局部坐标（毫米）。
    pub local_pos_mm: [i32; 3],
    /// 服务端权威采样时刻（游戏毫秒）。
    pub time_ms: u64,
    /// 单调递增的发布/采样版本号，用于拒绝旧帧复活。
    pub version: u64,
}

/// 解码任意版本的掉落物实体载荷（旧版 8 字节或 v2 扩展载荷）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodedDrop {
    /// 旧版 8 字节载荷（普通世界、无采样时刻）。
    Legacy(DropPayload),
    /// v2 扩展载荷（含维度、空间、参考系、局部坐标与采样时刻）。
    Meta(DropMeta),
}

impl DecodedDrop {
    /// 返回物品槽位下标。
    pub fn item_slot(&self) -> u32 {
        match self {
            Self::Legacy(p) => p.item_slot,
            Self::Meta(m) => m.item_slot,
        }
    }

    /// 返回堆叠数量。
    pub fn count(&self) -> u32 {
        match self {
            Self::Legacy(p) => p.count,
            Self::Meta(m) => m.count,
        }
    }
}

/// 将 [`DropMeta`] 编码为 v2 规范字节序列。
pub fn encode_drop_meta(meta: &DropMeta) -> Result<Vec<u8>, WireError> {
    if meta.count == 0 || meta.dim.is_empty() || meta.frame.is_empty() {
        return Err(WireError::BadRun);
    }
    let mut out = Vec::with_capacity(24 + meta.dim.len() + meta.frame.len());
    out.push(DROP_PAYLOAD_V2);
    out.extend_from_slice(&meta.item_slot.to_le_bytes());
    out.extend_from_slice(&meta.count.to_le_bytes());
    bytes(&mut out, meta.dim.as_bytes());
    match meta.space_id {
        None => out.push(0),
        Some(id) => {
            out.push(1);
            put(&mut out, u64::from(id));
        }
    }
    bytes(&mut out, meta.frame.as_bytes());
    coords(&mut out, meta.local_pos_mm);
    put(&mut out, meta.time_ms);
    put(&mut out, meta.version);
    Ok(out)
}

/// 解码 v2 扩展掉落物载荷，并校验物品槽位上界、正数量、非空标识与尾部无多余字节。
pub fn decode_drop_meta(payload: &[u8], table_len: u32) -> Result<DropMeta, WireError> {
    let mut input = Input::new(payload)?;
    if input.byte()? != DROP_PAYLOAD_V2 {
        return Err(WireError::BadKind(payload.first().copied().unwrap_or(0)));
    }
    let slot_bytes: [u8; 4] = input.take(4)?.try_into().unwrap();
    let count_bytes: [u8; 4] = input.take(4)?.try_into().unwrap();
    let item_slot = u32::from_le_bytes(slot_bytes);
    let count = u32::from_le_bytes(count_bytes);
    if item_slot >= table_len {
        return Err(WireError::BadPalette);
    }
    if count == 0 {
        return Err(WireError::BadRun);
    }
    let dim = std::str::from_utf8(input.bytes()?)
        .map_err(|_| WireError::BadRun)?
        .to_owned();
    if dim.is_empty() {
        return Err(WireError::BadRun);
    }
    let space_id = match input.byte()? {
        0 => None,
        1 => Some(u32::try_from(input.num()?).map_err(|_| WireError::BadRun)?),
        _ => return Err(WireError::BadRun),
    };
    let frame = std::str::from_utf8(input.bytes()?)
        .map_err(|_| WireError::BadRun)?
        .to_owned();
    if frame.is_empty() {
        return Err(WireError::BadRun);
    }
    let local_pos_mm = input.coords()?;
    let time_ms = input.num()?;
    let version = input.num()?;
    input.end()?;
    Ok(DropMeta {
        item_slot,
        count,
        dim,
        space_id,
        frame,
        local_pos_mm,
        time_ms,
        version,
    })
}

/// 解码任意版本掉落物载荷：长度恰好 8 字节走旧版，否则按 v2 扩展格式解析。
pub fn decode_drop_any(payload: &[u8], table_len: u32) -> Result<DecodedDrop, WireError> {
    if payload.len() == 8 {
        decode_drop_payload(payload, table_len).map(DecodedDrop::Legacy)
    } else if payload.first() == Some(&DROP_PAYLOAD_V2) {
        decode_drop_meta(payload, table_len).map(DecodedDrop::Meta)
    } else {
        Err(WireError::Truncated)
    }
}

/// 重映射掉落物载荷中的物品槽位下标，原样保留 v2 扩展元数据。
pub fn remap_drop_payload(
    payload: &[u8],
    table_len: u32,
    map_slot: impl FnOnce(u32) -> Option<u32>,
) -> Result<Vec<u8>, WireError> {
    match decode_drop_any(payload, table_len)? {
        DecodedDrop::Legacy(p) => {
            let local = map_slot(p.item_slot).ok_or(WireError::BadPalette)?;
            Ok(encode_drop_payload(DropPayload {
                item_slot: local,
                count: p.count,
            })
            .to_vec())
        }
        DecodedDrop::Meta(mut meta) => {
            meta.item_slot = map_slot(meta.item_slot).ok_or(WireError::BadPalette)?;
            encode_drop_meta(&meta)
        }
    }
}
