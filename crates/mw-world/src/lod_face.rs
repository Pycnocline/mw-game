//! 粗网格单个面的属性：天光与方块光取自面外侧，发光与液面标志由方块决定。

use crate::block::{BlockId, BlockRegistry, WHITE};
use crate::coords::Face;
use crate::face::FaceInfo;
use crate::mesh::{FLAG_EMISSIVE, FLAG_LIQUID_SURFACE};
use crate::world::BlockAccess;

/// 粗格某个面的属性。
pub(crate) fn face_info(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    id: BlockId,
    cell: [i32; 3],
    face: Face,
    s: i32,
) -> FaceInfo {
    let light = crate::lod_light::outside(world, registry, cell, face, s);
    let (sky, block) = (light.sky * 17, light.block * 17);
    let mut flags = 0;
    if registry.emission(id) > 0 {
        flags |= FLAG_EMISSIVE;
    }
    if registry.is_liquid(id) && face == Face::PosY {
        flags |= FLAG_LIQUID_SURFACE;
    }
    FaceInfo {
        texture: 0, // 由调用方按坡面规则填
        flags,
        ao: [0; 4],
        sky: [sky; 4],
        block: [block; 4],
        tint: [WHITE; 4],
    }
}
