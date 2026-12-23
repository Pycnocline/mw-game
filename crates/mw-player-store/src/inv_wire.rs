//! 单套背包的公开线上编码，供联机背包同步查询使用。
//!
//! 与玩家分片里的背包段同一格式（合成格非空时在末尾追加 `grid_wire` 的一段），只含一套 `PlayerInv`：物品用稳定物品键而不是服内编号，
//! 所以服务端与客户端各自的物品表只要键相同就能互读。

use crate::{armor_wire, grid_wire, inventory, PlayerError};
use mw_items::{ItemRegistry, PlayerInv};
use mw_save::{Reader, Writer};

/// 一份背包编码的字节上限，拒绝超限的编码与解码。
pub const MAX_INV_BYTES: usize = 1024 * 1024;

/// 把一套背包编码为稳定字节。背包与物品表不符、数据超限时返回 [`PlayerError::Invalid`]。
pub fn encode_inv(reg: &ItemRegistry, inv: &PlayerInv) -> Result<Vec<u8>, PlayerError> {
    let mut out = Writer::new();
    let mut remaining = MAX_INV_BYTES;
    inventory::write(&mut out, reg, inv, &mut remaining).map_err(PlayerError::Invalid)?;
    // 合成格只在非空时作为尾巴追加：空格的字节与此前逐字相同，旧编码照常能读。
    if inv.grid.slots().iter().any(Option::is_some) {
        grid_wire::write(&mut out, reg, inv, &mut remaining).map_err(PlayerError::Invalid)?;
    }
    // 护甲槽只在非空时追加，前导字节与合成格长度低字节区分。
    if inv.armor.slots().iter().any(Option::is_some) {
        out.u8(armor_wire::ARMOR_TAG);
        armor_wire::write(&mut out, reg, inv, &mut remaining).map_err(PlayerError::Invalid)?;
    }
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
    let mut inv = inventory::read(&mut r, reg).map_err(PlayerError::Invalid)?;
    if !r.is_empty() {
        let mut tag = r.u8().map_err(PlayerError::Invalid)?;
        if tag == mw_items::player::GRID_SLOTS as u8 {
            let head = [
                tag,
                r.u8().map_err(PlayerError::Invalid)?,
                r.u8().map_err(PlayerError::Invalid)?,
                r.u8().map_err(PlayerError::Invalid)?,
            ];
            if u32::from_le_bytes(head) as usize != mw_items::player::GRID_SLOTS {
                return Err(PlayerError::Invalid("合成格格数无效".into()));
            }
            grid_wire::read_body(&mut r, reg, &mut inv).map_err(PlayerError::Invalid)?;
            if r.is_empty() {
                return Ok(inv);
            }
            tag = r.u8().map_err(PlayerError::Invalid)?;
        }
        if tag != armor_wire::ARMOR_TAG {
            return Err(PlayerError::Invalid("背包编码尾段标记无效".into()));
        }
        armor_wire::read(&mut r, reg, &mut inv).map_err(PlayerError::Invalid)?;
    }
    if !r.is_empty() {
        return Err(PlayerError::Invalid("背包编码含多余字节".into()));
    }
    Ok(inv)
}
