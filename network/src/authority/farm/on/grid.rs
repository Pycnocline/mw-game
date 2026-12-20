//! 服务端世界读数：区块取自地形快照，水按存档方块编号对齐参考注册表。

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
                .and_then(|id| reference.def(id))
                .is_some_and(|def| def.liquid && !def.name.contains("lava"))
        })
        .collect())
}

pub(super) struct ServerGrid<'a> {
    pub terrain: &'a TerrainSnapshot,
    pub water: &'a [bool],
}

impl Grid for ServerGrid<'_> {
    fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.terrain.chunks.get(&pos)
    }
    fn is_water(&self, block: BlockId) -> bool {
        self.water.get(block.0 as usize).copied().unwrap_or(false)
    }
}
