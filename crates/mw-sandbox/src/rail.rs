//! 铁轨与加速铁轨的方块登记。
//!
//! 形状不存状态：相邻铁轨之间由客户端的连接臂自己接上，矿车走到哪看到哪。
//! 这里的外形是服务端与没有资源包时用的薄板。

use mw_world::{Aabb, BlockDef, BlockId, BlockRegistry, Registry, TextureLayout};

/// 普通铁轨的方块名。
pub const RAIL_BLOCK: &str = "base:rail";
/// 加速铁轨的方块名。
pub const BOOSTER_BLOCK: &str = "base:rail_booster";

/// 登记两种铁轨，返回新增编号。
pub fn register_rail_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let start = reg.len() as u32;
    for name in [RAIL_BLOCK, BOOSTER_BLOCK] {
        let textures = reg
            .texture_slots()
            .solid(name, TextureLayout::Cube)?
            .textures;
        let mut def = BlockDef::solid(name, textures[0]);
        def.textures = textures;
        def.solid = false;
        def.opaque = false;
        def.needs_support = true;
        def.break_ms = 400;
        def.shape = reg.intern_shape(vec![Aabb::new([0, 0, 0], [32, 4, 32])]);
        reg.register(def)?;
    }
    Ok((start..reg.len() as u32).map(BlockId).collect())
}
