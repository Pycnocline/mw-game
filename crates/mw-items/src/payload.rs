//! 物品堆上的方块实体内容：箱子拆下来带着里面的东西，放下去再还原。
//!
//! 载荷（[`Payload`]）存在物品附加数据里，键名是 `payload.<域名>`，值是一个版本字节加内容字节，
//! 所以它参与堆叠比较（内容不同的堆不合并）和存档，不需要另外的存储。
//! 接口见 `mw-payload`；这里只管把载荷放上物品、从物品取下，并让物品表充当 [`ItemKeys`]。

use crate::item::{ItemId, ItemRegistry, ItemStack};
use mw_payload::{ItemKeys, Payload, PayloadError, MAX_BYTES};

const PREFIX: &str = "payload.";

impl ItemKeys for ItemRegistry {
    fn key_of(&self, item: u32) -> Option<String> {
        ((item as usize) < self.len()).then(|| self.get(ItemId(item)).key.clone())
    }

    fn id_of(&self, key: &str) -> Option<u32> {
        self.id(key).map(|i| i.0)
    }
}

impl ItemRegistry {
    /// 物品堆上某个域的载荷；没有、或数据是空的返回 `None`。
    pub fn payload(&self, stack: ItemStack, domain: &str) -> Option<Payload> {
        let raw = self.entry(stack, &format!("{PREFIX}{domain}"))?;
        let (&version, bytes) = raw.split_first()?;
        Some(Payload {
            domain: domain.to_string(),
            version,
            bytes: bytes.to_vec(),
        })
    }

    /// 返回带上这份载荷的新堆，同域原有的被替换，原堆不变。超过 [`MAX_BYTES`] 报错。
    pub fn with_payload(
        &self,
        stack: ItemStack,
        payload: &Payload,
    ) -> Result<ItemStack, PayloadError> {
        if payload.bytes.len() > MAX_BYTES {
            return Err(PayloadError::TooLarge(payload.bytes.len()));
        }
        let mut raw = Vec::with_capacity(payload.bytes.len() + 1);
        raw.push(payload.version);
        raw.extend_from_slice(&payload.bytes);
        Ok(self.with_entry(stack, &format!("{PREFIX}{}", payload.domain), Some(raw)))
    }

    /// 返回去掉某个域载荷的新堆。
    pub fn without_payload(&self, stack: ItemStack, domain: &str) -> ItemStack {
        self.with_entry(stack, &format!("{PREFIX}{domain}"), None)
    }
}
