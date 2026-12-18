//! 资源包的三维模型接进方块表和贴图槽位。

use mw_scene::voxel::{models::Models, slots::TextureSlots, world_mesh::block_slots};
use mw_world::{BlockRegistry, Registry, Shape};

/// 把模型形状填进同名方块。资源包里有、方块表里没有的名称跳过（返回给调用方记日志）。
pub fn apply(registry: &mut Registry, models: &Models) -> Result<Vec<String>, String> {
    let mut unknown = Vec::new();
    for (name, shape) in &models.shapes {
        match registry.lookup(name) {
            Some(id) => registry.set_shape(id, Shape::Parts(shape.clone()))?,
            None => unknown.push(name.clone()),
        }
    }
    Ok(unknown)
}

/// 方块贴图和模型贴图合在一起分配驻留槽位。
pub fn slots(registry: &Registry, models: &Models) -> Result<TextureSlots, String> {
    TextureSlots::from_blocks_and(&block_slots(registry), models.textures().map(|t| t.0))
}

/// 管线方块的连接组：同组的互相连接。电缆 0，物品管 1，流体管 2。
pub fn conduit_group(name: &str) -> u8 {
    if name.contains("fluid_pipe") {
        2
    } else {
        u8::from(name.contains("pipe"))
    }
}
