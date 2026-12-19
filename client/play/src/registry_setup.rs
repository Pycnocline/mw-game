//! 方块表的装配：地形、机器、库网、窑炉与资源包模型，按固定顺序登记。

use mw_machine::register_machine_blocks;
use mw_scene::voxel::models::Models;
use mw_vault::{register_vault_blocks, vault_ores};
use mw_world::{BlockRegistry, Registry};
use mw_worldgen::Palette;

/// 返回方块表、带稀有矿的调色板，以及地形方块的结束编号。
pub(crate) fn build(models: &Models) -> Result<(Registry, Palette, u32), String> {
    let mut registry = Registry::new();
    let palette = Palette::register(&mut registry)?;
    let terrain_end = registry.len() as u32;
    register_machine_blocks(&mut registry)?;
    register_vault_blocks(&mut registry)?;
    for name in mw_mod_structure::KILN_BLOCKS {
        registry.register(mw_world::BlockDef::solid(name, 0))?;
    }
    for name in crate::models::apply(&mut registry, models)? {
        eprintln!("资源包有模型但方块表没有：{name}");
    }
    let palette = palette.with_rare_ores(vault_ores(&registry)?);
    Ok((registry, palette, terrain_end))
}
