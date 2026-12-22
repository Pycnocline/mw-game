//! 整体模型层用的世界与注册表外壳：登记的整格方块读作“幽灵”编号，其余原样转交。

use crate::block::{BlockDef, BlockRegistry};
use crate::chunk::Chunk;
use crate::coords::{BlockPos, ChunkPos, Face};
use crate::fluid_def::{FluidInfo, FluidKindDef};
use crate::light_rows::LightRows;
use crate::model::{ModelLayer, ModelSet};
use crate::state::{Aabb, StateInfo};
use crate::tool::HarvestReq;
use crate::world::{BlockAccess, Light};
use crate::BlockId;

/// 登记格读作这个编号：不出面，但像不透明方块一样遮住邻格的面，也就不会在板后面多画一层。
pub(crate) const GHOST: BlockId = BlockId(u32::MAX);

/// 把登记的整格方块读作 [`GHOST`]，逐格网格就不会为它们出面。
pub(crate) struct Hollow<'a> {
    pub(crate) inner: &'a dyn BlockAccess,
    pub(crate) registry: &'a dyn BlockRegistry,
    pub(crate) set: &'a ModelSet,
    pub(crate) layer: &'a ModelLayer,
}

impl BlockAccess for Hollow<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        let b = self.inner.block(pos)?;
        Some(
            if self.set.hides(pos) && self.layer.skinnable(self.registry, b) {
                GHOST
            } else {
                b
            },
        )
    }

    fn light(&self, pos: BlockPos) -> Light {
        self.inner.light(pos)
    }

    /// 没有登记格的区块原样给出，有的只能逐格问。
    fn chunk_ref(&self, pos: ChunkPos) -> Option<&Chunk> {
        if self.set.touches(pos) {
            None
        } else {
            self.inner.chunk_ref(pos)
        }
    }

    fn light_ref(&self, pos: ChunkPos) -> Option<&LightRows> {
        self.inner.light_ref(pos)
    }

    fn is_uniform_air(&self, pos: ChunkPos) -> bool {
        self.inner.is_uniform_air(pos)
    }
}

/// 在原注册表之上多认一个 [`GHOST`]：不可见、不透明、遮面；其余编号原样转交。
pub(crate) struct GhostRegistry<'a>(pub(crate) &'a dyn BlockRegistry);

macro_rules! forward {
    ($($name:ident -> $ret:ty),* $(,)?) => {
        $(fn $name(&self, id: BlockId) -> $ret {
            self.0.$name(id)
        })*
    };
}

impl BlockRegistry for GhostRegistry<'_> {
    fn def(&self, id: BlockId) -> Option<&BlockDef> {
        self.0.def(id)
    }
    fn lookup(&self, name: &str) -> Option<BlockId> {
        self.0.lookup(name)
    }
    fn len(&self) -> usize {
        self.0.len()
    }
    fn is_opaque(&self, id: BlockId) -> bool {
        id == GHOST || self.0.is_opaque(id)
    }
    fn is_visible(&self, id: BlockId) -> bool {
        id != GHOST && self.0.is_visible(id)
    }
    fn face_occludes(&self, id: BlockId, face: Face) -> bool {
        id == GHOST || self.0.face_occludes(id, face)
    }
    forward! {
        is_solid -> bool, is_liquid -> bool, is_usable -> bool, break_ms -> u32,
        harvest -> Option<HarvestReq>, is_translucent -> bool, is_waving -> bool,
        emission -> u8, emission_color -> [u8; 3], collision_boxes -> &[Aabb],
        is_partial -> bool, state -> Option<StateInfo>, light_filter -> u8,
        fluid -> Option<FluidInfo>,
    }
    fn has_coloured_light(&self) -> bool {
        self.0.has_coloured_light()
    }
    fn fluid_kind(&self, kind: u8) -> Option<&FluidKindDef> {
        self.0.fluid_kind(kind)
    }
    fn fluid_block(&self, kind: u8, level: u8) -> Option<BlockId> {
        self.0.fluid_block(kind, level)
    }
}
