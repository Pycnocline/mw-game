//! 单套背包的公开线上编码，供联机背包同步查询使用。
//!
//! 与玩家分片里的背包段同一格式，但只含一套 `PlayerInv`：物品用稳定物品键而不是服内编号，
//! 所以服务端与客户端各自的物品表只要键相同就能互读。

use crate::{inventory, PlayerError};
use mw_items::{ItemRegistry, PlayerInv};
use mw_save::{Reader, Writer};

/// 一份背包编码的字节上限，拒绝超限的编码与解码。
pub const MAX_INV_BYTES: usize = 1024 * 1024;

/// 把一套背包编码为稳定字节。背包与物品表不符、数据超限时返回 [`PlayerError::Invalid`]。
pub fn encode_inv(reg: &ItemRegistry, inv: &PlayerInv) -> Result<Vec<u8>, PlayerError> {
    let mut out = Writer::new();
    let mut remaining = MAX_INV_BYTES;
    inventory::write(&mut out, reg, inv, &mut remaining).map_err(PlayerError::Invalid)?;
    let bytes = out.finish();
    if bytes.len() > MAX_INV_BYTES {
        return Err(PlayerError::Invalid("背包编码过大".into()));
    }
    Ok(bytes)
}

/// 解码 [`encode_inv`] 的输出。未知物品键、越界格数、多余字节都拒绝。
pub fn decode_inv(reg: &ItemRegistry, bytes: &[u8]) -> Result<PlayerInv, PlayerError> {
    if bytes.len() > MAX_INV_BYTES {
        return Err(PlayerError::Invalid("背包编码过大".into()));
    }
    let mut r = Reader::new(bytes);
    let inv = inventory::read(&mut r, reg).map_err(PlayerError::Invalid)?;
    if !r.is_empty() {
        return Err(PlayerError::Invalid("背包编码含多余字节".into()));
    }
    Ok(inv)
}
