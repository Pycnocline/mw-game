//! 砂床和青铜钟的方块。浇铸规则在 `mw-casting`，这里只登记方块。

use mw_world::{BlockDef, BlockId, Registry, TextureLayout};

/// 砂床。
pub const CASTING_BED: &str = "base:casting_bed";
/// 青铜钟，右键敲响。
pub const BRONZE_BELL: &str = "base:bronze_bell";

/// 登记砂床和青铜钟，返回它们的编号。
pub fn register_casting_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut slots = reg.texture_slots();
    [CASTING_BED, BRONZE_BELL]
        .into_iter()
        .map(|name| {
            let textures = slots.solid(name, TextureLayout::Cube)?.textures;
            let mut def = BlockDef::solid(name, textures[0]);
            def.textures = textures;
            def.opaque = false;
            def.usable = true;
            def.break_ms = 900;
            reg.register(def)
        })
        .collect()
}
