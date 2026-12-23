//! 服务端世界读数：区块取自地形快照，水、不透明度与发光等级按存档方块编号对齐参考注册表。

use crate::authority::block_table::reference;
use crate::authority::terrain::TerrainSnapshot;
use anyhow::Result;
use mw_mod_farm::host::Grid;
use mw_world::{BlockId, BlockRegistry, Chunk, ChunkPos};

/// 按存档方块编号标出水（不含岩浆）。参考表里没有的名称不是水。
pub(super) fn water_table(names: &[String]) -> Result<Vec<bool>> {
    let reference = reference()?;
    Ok(names
        .iter()
        .map(|name| {
            reference
                .lookup(name)
                .is_some_and(|id| reference.fluid_class(id) == Some(mw_world::FluidClass::Water))
        })
        .collect())
}

/// 按存档方块编号标出不透明方块（遮挡露天光照）。参考表里没有的名称默认透明。
pub(super) fn opaque_table(names: &[String]) -> Result<Vec<bool>> {
    let reference = reference()?;
    Ok(names
        .iter()
        .map(|name| {
            reference
                .lookup(name)
                .is_some_and(|id| reference.is_opaque(id))
        })
        .collect())
}

/// 按存档方块编号标出发光等级（0~15）。参考表里没有的名称默认不发光。
pub(super) fn emission_table(names: &[String]) -> Result<Vec<u8>> {
    let reference = reference()?;
    Ok(names
        .iter()
        .map(|name| {
            reference
                .lookup(name)
                .map_or(0, |id| reference.emission(id))
        })
        .collect())
}

pub(super) struct ServerGrid<'a> {
    pub terrain: &'a TerrainSnapshot,
    pub water: &'a [bool],
    pub opaque: &'a [bool],
    pub emission: &'a [u8],
}

impl Grid for ServerGrid<'_> {
    fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.terrain.chunks.get(&pos)
    }
    fn is_water(&self, block: BlockId) -> bool {
        self.water.get(block.0 as usize).copied().unwrap_or(false)
    }
    fn is_opaque(&self, block: BlockId) -> bool {
        self.opaque.get(block.0 as usize).copied().unwrap_or(false)
    }
    fn light_emission(&self, block: BlockId) -> u8 {
        self.emission.get(block.0 as usize).copied().unwrap_or(0)
    }
}
