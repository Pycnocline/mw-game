//! 护甲槽在玩家分片里的编码，分片版本 5 起追加在合成格之后。
//!
//! 先生存背包的护甲槽，再创造背包的护甲槽；每份是 `u32` 格数（固定为 [`ARMOR_SLOTS`]）
//! 加这么多个物品堆。只有任一份护甲槽非空时分片才写版本 5；两份都空时保持版本 3 或 4，
//! 字节与此前逐字相同。版本 1 至 4 的分片读出时护甲槽为空。
//! 背包同步查询的编码（`inv_wire`）在护甲槽非空时以单字节标记 [`ARMOR_TAG`] 引出本段。

use crate::inventory::{read_stack, validate, write_stack};
use mw_items::armor::ARMOR_SLOTS;
use mw_items::{ItemRegistry, PlayerInv};
use mw_save::{Reader, Writer};

/// `inv_wire` 中护甲可选尾段的前导标记（与 `grid_wire` 长度低字节 `9` 区分）。
pub(crate) const ARMOR_TAG: u8 = 0xA0;

/// 两套背包的护甲槽是否都是空的。
pub(crate) fn both_empty(survival: &PlayerInv, creative: &PlayerInv) -> bool {
    [survival, creative]
        .iter()
        .all(|p| p.armor.slots().iter().all(Option::is_none))
}

/// 写一套背包的护甲槽。`remaining` 是整份分片剩余的物品数据额度。
pub(crate) fn write(
    w: &mut Writer,
    reg: &ItemRegistry,
    p: &PlayerInv,
    remaining: &mut usize,
) -> Result<(), String> {
    w.u32(p.armor.len() as u32);
    for slot in p.armor.slots() {
        write_stack(w, reg, *slot, remaining)?;
    }
    Ok(())
}

/// 读一套背包的护甲槽并按物品表复核整套背包。
pub(crate) fn read(
    r: &mut Reader<'_>,
    reg: &ItemRegistry,
    p: &mut PlayerInv,
) -> Result<(), String> {
    if r.u32()? as usize != ARMOR_SLOTS {
        return Err("护甲槽格数无效".into());
    }
    for i in 0..ARMOR_SLOTS {
        p.armor.set(i, read_stack(r, reg)?);
    }
    validate(reg, p)
}
