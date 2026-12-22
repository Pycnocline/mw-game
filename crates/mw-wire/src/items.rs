//! 线上只追加物品名称表、稳定重映射及掉落物载荷编解码。
//!
//! 载荷经 [`Kind::ItemTable`]（线标签 `9`）传输，槽位只追加不重排；
//! 接收端通过 [`ItemTable::remap_to`] 将远端槽位映射到本机注册顺序，缺失项绝不回退到 `0`。

use crate::{
    codec::{bytes, put, Input},
    frame::{open, try_seal, Kind},
    WireError,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// 公开场景中代表世界掉落物实体的协议类型编号。
pub const DROP_ENTITY_KIND: u16 = 1;

/// 一条只追加的线上物品名称表更新载荷。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemTableUpdate {
    /// 接收端应已同步的条目总数。
    pub base_len: u32,
    /// 自 `base_len` 起追加的稳定物品名称列表。
    pub names: Vec<String>,
}

/// 远端物品槽位到本机物品句柄的只读映射表。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemRemap {
    to_local: Vec<Option<u32>>,
    missing: Vec<String>,
}

impl ItemRemap {
    /// 将远端槽位转换为本机物品句柄；未知或越界槽位返回 `None`，绝不回退到 `0`。
    pub fn apply(&self, remote_slot: u32) -> Option<u32> {
        self.to_local.get(remote_slot as usize).copied().flatten()
    }

    /// 返回本机注册表中缺失的远端物品稳定名称列表。
    pub fn missing(&self) -> &[String] {
        &self.missing
    }

    /// 远端物品表中的每一项是否都能在本机找到对应句柄。
    pub fn is_complete(&self) -> bool {
        self.missing.is_empty()
    }
}

/// 会话级只追加物品名称表，维护远端槽位与稳定物品名称的一一对应关系。
/// 每个区块视图都带一份，克隆只加引用计数，追加时才复制。
#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct ItemTable {
    names: Arc<Vec<String>>,
    by_name: Arc<BTreeMap<String, u32>>,
}

impl ItemTable {
    /// 创建空的物品名称表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 从完整有序稳定名称列表构建物品名称表，拒绝空名称与重复名称。
    pub fn from_names(names: Vec<String>) -> Result<Self, WireError> {
        let mut table = Self::new();
        table.apply(&ItemTableUpdate { base_len: 0, names })?;
        Ok(table)
    }

    /// 按只追加语义应用一段更新；若 `base_len` 不等于当前长度则返回 [`WireError::TableGap`]。
    pub fn apply(&mut self, update: &ItemTableUpdate) -> Result<(), WireError> {
        let have = self.len();
        if update.base_len != have {
            return Err(WireError::TableGap {
                have,
                base: update.base_len,
            });
        }
        if update.names.len() > (u32::MAX - have) as usize {
            return Err(WireError::BadPalette);
        }
        let mut staged = BTreeSet::new();
        for name in &update.names {
            if name.is_empty() || self.by_name.contains_key(name) || !staged.insert(name) {
                return Err(WireError::BadPalette);
            }
        }
        let names = Arc::make_mut(&mut self.names);
        let by_name = Arc::make_mut(&mut self.by_name);
        for name in &update.names {
            by_name.insert(name.clone(), names.len() as u32);
            names.push(name.clone());
        }
        Ok(())
    }

    /// 当前已同步的物品名称总数。
    pub fn len(&self) -> u32 {
        self.names.len() as u32
    }

    /// 名称表是否为空。
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// 按远端槽位顺序排列的稳定名称切片。
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// 按远端槽位查询稳定物品名称。
    pub fn name(&self, slot: u32) -> Option<&str> {
        self.names.get(slot as usize).map(String::as_str)
    }

    /// 按稳定物品名称查询远端槽位。
    pub fn slot(&self, name: &str) -> Option<u32> {
        self.by_name.get(name).copied()
    }

    /// 导出自 `base_len` 起的增量名称表后缀；若 `base_len` 大于当前长度则返回 `TableGap`。
    pub fn slice_from(&self, base_len: u32) -> Result<ItemTableUpdate, WireError> {
        if base_len > self.len() {
            return Err(WireError::TableGap {
                have: self.len(),
                base: base_len,
            });
        }
        Ok(ItemTableUpdate {
            base_len,
            names: self.names[base_len as usize..].to_vec(),
        })
    }

    /// 将当前远端物品表按稳定名称映射到本机物品名称列表的下标顺序。
    pub fn remap_to(&self, local_names: &[String]) -> ItemRemap {
        let mut local_index = BTreeMap::new();
        for (idx, name) in local_names.iter().enumerate() {
            if !name.is_empty() {
                local_index.entry(name.as_str()).or_insert(idx as u32);
            }
        }
        let mut to_local = Vec::with_capacity(self.names.len());
        let mut missing = Vec::new();
        for name in self.names.iter() {
            match local_index.get(name.as_str()).copied() {
                Some(slot) => to_local.push(Some(slot)),
                None => {
                    to_local.push(None);
                    missing.push(name.clone());
                }
            }
        }
        ItemRemap { to_local, missing }
    }
}

/// 掉落物实体的规范公开载荷：物品表槽位与正整数堆叠数量。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DropPayload {
    /// 对应当前物品名称表中的槽位下标。
    pub item_slot: u32,
    /// 掉落物堆叠数量，必须大于 `0`。
    pub count: u32,
}

/// 将 [`ItemTableUpdate`] 编码为规范 varint 载荷。
pub fn encode_item_table(update: &ItemTableUpdate) -> Vec<u8> {
    let mut out = Vec::new();
    put(&mut out, update.base_len.into());
    put(&mut out, update.names.len() as u64);
    for name in &update.names {
        bytes(&mut out, name.as_bytes());
    }
    out
}

/// 从载荷解码 [`ItemTableUpdate`]，拒绝空名称、非法 UTF-8、长度溢出与尾部多余字节。
pub fn decode_item_table(payload: &[u8]) -> Result<ItemTableUpdate, WireError> {
    let mut input = Input::new(payload)?;
    let base_len = input.small()?;
    let count = input.small()?;
    base_len.checked_add(count).ok_or(WireError::BadPalette)?;
    if count as usize > input.0.len() {
        return Err(WireError::Truncated);
    }
    let mut names = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let name = std::str::from_utf8(input.bytes()?).map_err(|_| WireError::BadPalette)?;
        if name.is_empty() {
            return Err(WireError::BadPalette);
        }
        names.push(name.to_owned());
    }
    input.end()?;
    Ok(ItemTableUpdate { base_len, names })
}

/// 将 [`ItemTableUpdate`] 封装为带魔数、版本号与 CRC32 的 [`Kind::ItemTable`] 线框。
pub fn seal_item_table(version: u16, update: &ItemTableUpdate) -> Result<Vec<u8>, WireError> {
    try_seal(version, Kind::ItemTable, &encode_item_table(update))
}

/// 校验并打开线框，解码其中的 [`ItemTableUpdate`]；非物品表帧返回 [`WireError::BadKind`]。
pub fn open_item_table(frame: &[u8]) -> Result<(u16, ItemTableUpdate), WireError> {
    let (version, kind, payload) = open(frame)?;
    if kind != Kind::ItemTable {
        return Err(WireError::BadKind(kind.tag()));
    }
    Ok((version, decode_item_table(payload)?))
}

/// 将 [`DropPayload`] 编码为 8 字节小端序列 `[item_slot, count]`。
pub fn encode_drop_payload(drop: DropPayload) -> [u8; 8] {
    let mut out = [0u8; 8];
    out[..4].copy_from_slice(&drop.item_slot.to_le_bytes());
    out[4..].copy_from_slice(&drop.count.to_le_bytes());
    out
}

/// 解码掉落物实体载荷并校验长度、槽位上界（相对于 `table_len`）与正数量。
pub fn decode_drop_payload(payload: &[u8], table_len: u32) -> Result<DropPayload, WireError> {
    let raw: &[u8; 8] = payload.try_into().map_err(|_| WireError::Truncated)?;
    let item_slot = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
    let count = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]);
    if item_slot >= table_len {
        return Err(WireError::BadPalette);
    }
    if count == 0 {
        return Err(WireError::BadRun);
    }
    Ok(DropPayload { item_slot, count })
}
