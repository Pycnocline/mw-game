//! 可开关的两格高木门方块定义与登记。
//!
//! 门分为上下两格、开关两种状态，共四个方块名，统一使用单冒号以匹配资源包模型命名，
//! 并独立于基础建筑与家具分组登记，以免改动既有世界的方块编号。

use mw_world::{Aabb, BlockDef, BlockId, BlockRegistry, Registry, TextureLayout};

/// 木门下半格（关闭）。
pub const WOODEN_DOOR_LOWER_CLOSED: &str = "base:wooden_door_lower_closed";
/// 木门上半格（关闭）。
pub const WOODEN_DOOR_UPPER_CLOSED: &str = "base:wooden_door_upper_closed";
/// 木门下半格（打开）。
pub const WOODEN_DOOR_LOWER_OPEN: &str = "base:wooden_door_lower_open";
/// 木门上半格（打开）。
pub const WOODEN_DOOR_UPPER_OPEN: &str = "base:wooden_door_upper_open";

/// 按固定顺序返回木门四个状态的方块名。
pub fn door_block_names() -> [&'static str; 4] {
    [
        WOODEN_DOOR_LOWER_CLOSED,
        WOODEN_DOOR_UPPER_CLOSED,
        WOODEN_DOOR_LOWER_OPEN,
        WOODEN_DOOR_UPPER_OPEN,
    ]
}

/// 在注册表末尾登记木门四个方块，复用 `base:planks` 的纹理槽位（若缺失则分配一个新槽）。
pub fn register_door_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let textures = match reg.lookup("base:planks").and_then(|id| reg.def(id)) {
        Some(def) => def.textures,
        None => {
            let mut slots = reg.texture_slots();
            slots
                .solid(WOODEN_DOOR_LOWER_CLOSED, TextureLayout::Cube)?
                .textures
        }
    };
    let closed_shape = reg.intern_shape(vec![Aabb::new([0, 0, 0], [32, 32, 6])]);
    let open_shape = reg.intern_shape(vec![Aabb::new([0, 0, 0], [6, 32, 32])]);
    let specs = [
        (WOODEN_DOOR_LOWER_CLOSED, true, true, closed_shape.clone()),
        (WOODEN_DOOR_UPPER_CLOSED, true, false, closed_shape),
        (WOODEN_DOOR_LOWER_OPEN, false, true, open_shape.clone()),
        (WOODEN_DOOR_UPPER_OPEN, false, false, open_shape),
    ];
    let mut ids = Vec::with_capacity(specs.len());
    for (name, solid, needs_support, shape) in specs {
        let mut def = BlockDef::solid(name, textures[0]);
        def.textures = textures;
        def.solid = solid;
        def.opaque = false;
        def.usable = true;
        def.needs_support = needs_support;
        def.break_ms = 1000;
        def.shape = shape;
        ids.push(reg.register(def)?);
    }
    Ok(ids)
}
