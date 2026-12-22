//! 哪些贴图要进世界的贴图数组，以及它们的驻留槽位。

use mw_scene::voxel::{models::Models, slots::TextureSlots, world_mesh::block_slots};
use mw_world::{BlockRegistry, Registry};
use std::collections::HashSet;

/// 世界里会画到的模型贴图和图标：逻辑编号与贴图名。
///
/// 掉落的方块物品画成小方块，用不到平面图标；这些图标不进贴图数组，省下的层留给方块。
pub fn textures<'a>(registry: &Registry, models: &'a Models) -> Vec<(u32, &'a str)> {
    let (cubes, sprites): (Vec<_>, Vec<_>) = models
        .icons()
        .partition(|(key, _)| registry.lookup(key).is_some());
    let sprites: HashSet<u32> = sprites.into_iter().map(|(_, id)| id).collect();
    let unused: HashSet<u32> = cubes
        .into_iter()
        .map(|(_, id)| id)
        .filter(|id| !sprites.contains(id))
        .collect();
    models
        .textures()
        .filter(|(id, name)| !(name.starts_with("item/") && unused.contains(id)))
        .collect()
}

/// 方块贴图和模型贴图合在一起分配驻留槽位。
pub fn slots(registry: &Registry, models: &Models) -> Result<TextureSlots, String> {
    let used = textures(registry, models);
    TextureSlots::from_blocks_and(&block_slots(registry), used.into_iter().map(|t| t.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::BlockDef;

    #[test]
    fn icons_of_blocks_take_no_layer() {
        let mut registry = Registry::new();
        registry.register(BlockDef::solid("base:stone", 1)).unwrap();
        let mut models = Models::default();
        let icons = r#"{"icons":[
            {"key":"base:stone","texture":"item/stone"},
            {"key":"base:apple","texture":"item/apple"},
            {"key":"base:pebble","texture":"item/stone_small"}]}"#;
        models.add_icons(icons).unwrap();
        let names: Vec<&str> = textures(&registry, &models)
            .into_iter()
            .map(|(_, name)| name)
            .collect();
        assert_eq!(names, ["item/apple", "item/stone_small"]);
    }
}
