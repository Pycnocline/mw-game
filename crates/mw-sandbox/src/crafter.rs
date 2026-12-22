//! 自动合成器方块的登记。合成规则在 `mw_mod_containers::crafter`。
//!
//! 放在漏斗之后登记，以免改动既有方块的编号。

use mw_world::{BlockDef, BlockId, BlockRegistry, Registry, TextureLayout};

/// 合成器方块名。
pub const CRAFTER_BLOCK: &str = "base:crafter";

/// 登记自动合成器。
pub fn register_crafter_block(reg: &mut Registry) -> Result<BlockId, String> {
    let textures = match reg.lookup("base:iron_block").and_then(|id| reg.def(id)) {
        Some(def) => def.textures,
        None => {
            let mut slots = reg.texture_slots();
            slots.solid(CRAFTER_BLOCK, TextureLayout::Cube)?.textures
        }
    };
    let mut def = BlockDef::solid(CRAFTER_BLOCK, textures[0]);
    def.textures = textures;
    def.break_ms = 900;
    reg.register(def)
}
