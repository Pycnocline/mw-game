//! 可制作、可绑定重生点并跳过夜晚的床方块定义与登记。
//!
//! 独立于基础建筑与家具分组登记（放在库网方块与木门之后），以免改动既有世界的方块编号。

use mw_world::{Aabb, BlockDef, BlockId, BlockRegistry, Registry, TextureLayout};

/// 床方块名。
pub const BED_BLOCK: &str = "base:bed";

/// 在注册表末尾登记 `base:bed`，复用 `base:planks` 的纹理槽位（缺失时分配新槽）。
pub fn register_bed_block(reg: &mut Registry) -> Result<BlockId, String> {
    let textures = match reg.lookup("base:planks").and_then(|id| reg.def(id)) {
        Some(def) => def.textures,
        None => {
            let mut slots = reg.texture_slots();
            slots.solid(BED_BLOCK, TextureLayout::Cube)?.textures
        }
    };
    let shape = reg.intern_shape(vec![Aabb::new([0, 0, 0], [32, 18, 32])]);
    let mut def = BlockDef::solid(BED_BLOCK, textures[0]);
    def.textures = textures;
    def.solid = true;
    def.opaque = false;
    def.usable = true;
    def.needs_support = true;
    def.break_ms = 600;
    def.shape = shape;
    reg.register(def)
}
