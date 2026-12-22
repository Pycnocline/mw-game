//! 炸药方块的登记。引信、冲击波和破坏规则在 `mw-mod-blast`，这里只有方块本身。
//!
//! 点着的炸药是另一个方块：外形相同、会发光，拆下来仍是普通炸药。

use mw_world::{BlockId, Registry, TextureLayout};

/// 炸药方块名。
pub const CHARGE_BLOCK: &str = "base:charge";
/// 引信正在烧的炸药。
pub const CHARGE_LIT_BLOCK: &str = "base:charge_lit";

/// 登记炸药与点着的炸药，返回两个编号。
pub fn register_charge_blocks(reg: &mut Registry) -> Result<[BlockId; 2], String> {
    let mut slots = reg.texture_slots();
    let mut plain = slots.solid(CHARGE_BLOCK, TextureLayout::Capped)?;
    // 徒手很快就能收走，摆错了不费事。
    plain.break_ms = 300;
    let mut lit = slots.solid(CHARGE_LIT_BLOCK, TextureLayout::Capped)?;
    lit.break_ms = plain.break_ms;
    (lit.emission, lit.emission_color) = (11, [0xff, 0x9c, 0x48]);
    Ok([reg.register(plain)?, reg.register(lit)?])
}
