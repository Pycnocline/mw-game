//! 粗网格单个面的属性：天光与方块光取自面外侧，发光与液面标志由方块决定。

use crate::block::{BlockId, WHITE};
use crate::coords::Face;
use crate::face::FaceInfo;
use crate::lod_near::Near;
use crate::mesh::{FLAG_EMISSIVE, FLAG_LIQUID_SURFACE};
use mw_coord::Coord;

/// 粗格某个面的属性。
pub(crate) fn face_info(
    near: &Near,
    id: BlockId,
    cell: [Coord; 3],
    face: Face,
    s: i32,
) -> FaceInfo {
    let light = crate::lod_light::outside(near, cell, face, s);
    let registry = near.registry;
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
