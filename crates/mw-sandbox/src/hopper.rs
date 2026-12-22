//! 漏斗方块的定义与登记。搬运规则在 `mw_mod_containers::hopper`，这里只登记方块。
//!
//! 独立于基础建材分组、放在床之后登记，以免改动既有方块的编号。

use mw_world::{BlockDef, BlockId, BlockRegistry, Registry, StateKind, TextureLayout};

/// 漏斗方块名；也是朝北那个变体和物品对应的方块。
pub const HOPPER_BLOCK: &str = "base:hopper";

/// 登记漏斗的五个朝向（北、东、南、西、下），返回它们的编号。
pub fn register_hopper_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let textures = match reg.lookup("base:iron_block").and_then(|id| reg.def(id)) {
        Some(def) => def.textures,
        None => {
            let mut slots = reg.texture_slots();
            slots.solid(HOPPER_BLOCK, TextureLayout::Cube)?.textures
        }
    };
    let mut def = BlockDef::solid(HOPPER_BLOCK, textures[0]);
    def.textures = textures;
    def.opaque = false;
    def.break_ms = 900;
    let first = reg.register_stateful(def, StateKind::Mounted)?;
    let count = u32::from(StateKind::Mounted.variants());
    Ok((0..count).map(|i| BlockId(first.0 + i)).collect())
}
