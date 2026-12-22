//! 自动合成器方块的登记。合成规则在 `mw_mod_containers::crafter`。
//!
//! 放在漏斗之后登记，以免改动既有方块的编号。

use mw_world::{BlockId, Registry, TextureLayout};

/// 合成器方块名。
pub const CRAFTER_BLOCK: &str = "base:crafter";

/// 登记自动合成器。
pub fn register_crafter_block(reg: &mut Registry) -> Result<BlockId, String> {
    // 顶面是工作台面，侧面和底面是铁皮：不能借铁块的贴图编号，否则整块都显示成铁块。
    let mut slots = reg.texture_slots();
    let mut def = slots.solid(CRAFTER_BLOCK, TextureLayout::Faced)?;
    let [side, _, top, _, bottom, _] = def.textures;
    def.textures = [side, side, top, bottom, side, side];
    def.break_ms = 900;
    reg.register(def)
}
