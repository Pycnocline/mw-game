//! 合成格在玩家分片里的编码，分片版本 4 起追加在各维度位置表之后。
//!
//! 先生存背包的格，再创造背包的格；每份是 `u32` 格数（固定为 [`GRID_SLOTS`]）加这么多个物品堆，
//! 物品堆的写法与背包里的相同（空格是空键）。只有任一份合成格非空时分片才写版本 4，
//! 两份都空时仍写版本 3，字节与此前逐字相同；版本 1 至 3 的分片读出时合成格为空。
//! 背包同步查询的编码（`inv_wire`）在合成格非空时把同一种段追加在末尾，空时不带。

use crate::inventory::{read_stack, validate, write_stack};
use mw_items::player::GRID_SLOTS;
use mw_items::{ItemRegistry, PlayerInv};
use mw_save::{Reader, Writer};

/// 两套背包的合成格是否都是空的。
pub(crate) fn both_empty(survival: &PlayerInv, creative: &PlayerInv) -> bool {
    [survival, creative]
        .iter()
        .all(|p| p.grid.slots().iter().all(Option::is_none))
}

/// 写一套背包的合成格。`remaining` 是整份分片剩余的物品数据额度。
pub(crate) fn write(
    w: &mut Writer,
    reg: &ItemRegistry,
    p: &PlayerInv,
    remaining: &mut usize,
) -> Result<(), String> {
    w.u32(p.grid.len() as u32);
    for slot in p.grid.slots() {
        write_stack(w, reg, *slot, remaining)?;
    }
    Ok(())
}

/// 读一套背包的合成格并按物品表复核整套背包。
pub(crate) fn read(
    r: &mut Reader<'_>,
    reg: &ItemRegistry,
    p: &mut PlayerInv,
) -> Result<(), String> {
    if r.u32()? as usize != GRID_SLOTS {
        return Err("合成格格数无效".into());
    }
    read_body(r, reg, p)
}

/// 在已读出合成格长度头之后读取格子内容并复核整套背包。
pub(crate) fn read_body(
    r: &mut Reader<'_>,
    reg: &ItemRegistry,
    p: &mut PlayerInv,
) -> Result<(), String> {
    for i in 0..GRID_SLOTS {
        p.grid.set(i, read_stack(r, reg)?);
    }
    validate(reg, p)
}
