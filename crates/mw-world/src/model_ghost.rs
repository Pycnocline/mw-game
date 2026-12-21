//! 整体模型层用的注册表外壳：多认一个“幽灵”编号，其余原样转交。

use crate::block::{BlockDef, BlockRegistry};
use crate::coords::Face;
use crate::fluid_def::{FluidInfo, FluidKindDef};
use crate::model::GHOST;
use crate::state::{Aabb, StateInfo};
use crate::tool::HarvestReq;
use crate::BlockId;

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
