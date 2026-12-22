use crate::{
    codec::{bytes, put, Input},
    WireError,
};
use mw_world::{BlockRegistry, IdRemap, NameTable};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableUpdate {
    pub base_len: u32,
    pub names: Vec<String>,
}

/// 会话方块名称表。每个区块视图都带一份，克隆只加引用计数，追加时才复制。
#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct SessionTable {
    names: Arc<Vec<String>>,
}
impl SessionTable {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn apply(&mut self, u: &TableUpdate) -> Result<(), WireError> {
        if u.base_len != self.len() {
            return Err(WireError::TableGap {
                have: self.len(),
                base: u.base_len,
            });
        }
        if u.names.len() > (u32::MAX - self.len()) as usize {
            return Err(WireError::BadPalette);
        }
        Arc::make_mut(&mut self.names).extend_from_slice(&u.names);
        Ok(())
    }
    pub fn len(&self) -> u32 {
        self.names.len() as u32
    }
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
    /// 当前会话方块名称表的只读切片，顺序与线上槽位一致。
    pub fn names(&self) -> &[String] {
        &self.names
    }
    /// 导出自 `base_len` 起的增量名称表后缀；若 `base_len` 超出当前长度则返回 `TableGap`。
    pub fn slice_from(&self, base_len: u32) -> Result<TableUpdate, WireError> {
        if base_len > self.len() {
            return Err(WireError::TableGap {
                have: self.len(),
                base: base_len,
            });
        }
        Ok(TableUpdate {
            base_len,
            names: self.names[base_len as usize..].to_vec(),
        })
    }
    pub fn remap_to(&self, reg: &dyn BlockRegistry) -> IdRemap {
        NameTable::from_names(self.names.to_vec()).remap_to(reg)
    }
}
pub fn encode_table(u: &TableUpdate) -> Vec<u8> {
    let mut out = Vec::new();
    put(&mut out, u.base_len.into());
    put(&mut out, u.names.len() as u64);
    for name in &u.names {
        bytes(&mut out, name.as_bytes())
    }
    out
}
pub fn decode_table(payload: &[u8]) -> Result<TableUpdate, WireError> {
    let mut input = Input::new(payload)?;
    let base_len = input.small()?;
    let count = input.small()?;
    base_len.checked_add(count).ok_or(WireError::BadPalette)?;
    if count as usize > input.0.len() {
        return Err(WireError::Truncated);
    }
    let mut names = Vec::new();
    for _ in 0..count {
        let s = std::str::from_utf8(input.bytes()?).map_err(|_| WireError::BadPalette)?;
        names.push(s.to_owned());
    }
    input.end()?;
    Ok(TableUpdate { base_len, names })
}
