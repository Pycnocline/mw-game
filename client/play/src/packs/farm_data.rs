//! 农耕玩法包的常量、作物表与物品/配方声明来自共享的 `mw-farm-host`，
//! 这里只保留以单机世界与注册表为参数的采样入口。

use mw_world::{BlockId, BlockRegistry, Chunk, ChunkPos, Registry, World};
#[cfg(test)]
use mw_world::{BlockPos, WorldEvent};
#[cfg(test)]
use std::collections::BTreeSet;

#[cfg(test)]
pub(crate) use mw_mod_farm::host::{source_changed, Water, WaterChanges, DRY};
pub use mw_mod_farm::host::{
    CROP_STAGE_BLOCKS, FARMLAND_BLOCK, FARM_PACK_ID, FARM_PLOTS_DOMAIN, PRODUCE_WHEAT, SEED_WHEAT,
    WOODEN_HOE,
};

/// 单机世界与注册表组成的采样读数。
pub(crate) struct ClientGrid<'a> {
    pub world: &'a World,
    pub registry: &'a Registry,
}

impl mw_mod_farm::host::Grid for ClientGrid<'_> {
    fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.world.chunk(pos)
    }
    fn is_water(&self, block: BlockId) -> bool {
        self.registry.fluid_class(block) == Some(mw_world::FluidClass::Water)
    }
    fn is_opaque(&self, block: BlockId) -> bool {
        self.registry.def(block).is_some_and(|d| d.opaque)
    }
    fn light_emission(&self, block: BlockId) -> u8 {
        self.registry.def(block).map_or(0, |d| d.emission)
    }
}

#[cfg(test)]
pub(crate) fn water_changes(
    world: &World,
    registry: &Registry,
    events: &[WorldEvent],
    dirty: &mut BTreeSet<ChunkPos>,
) -> WaterChanges {
    mw_mod_farm::host::water_changes(&ClientGrid { world, registry }, events, dirty)
}

#[cfg(test)]
pub(crate) fn sample_water(
    world: &World,
    registry: &Registry,
    pos: BlockPos,
    water: Water,
    changes: &WaterChanges,
) -> Water {
    mw_mod_farm::host::sample_water(&ClientGrid { world, registry }, pos, water, changes)
}
