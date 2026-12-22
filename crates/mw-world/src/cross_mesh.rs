//! 花草的十字面片：沿格子两条对角线各立一片，双面可见，整张贴图铺满。

use crate::block::{BlockDef, BlockId, BlockRegistry};
use crate::coords::BlockPos;
use crate::cover::mesh_tall;
use crate::face::Sampler;
use crate::mesh::{ChunkMesh, Vertex, FLAG_EMISSIVE, FLAG_WAVING};
use crate::state::Shape;

/// 面片按 +Z 面着色与取贴图（[`crate::Face::ALL`] 的第 4 个），贴图横向沿 x、纵向沿 y。
const LOOK_FACE: u8 = 4;

/// 两片的底边：从 (x0, z0) 到 (x1, z1)。
const PLANES: [[[f32; 2]; 2]; 2] = [[[0.0, 0.0], [1.0, 1.0]], [[0.0, 1.0], [1.0, 0.0]]];

/// 远景粗网格里要不要算上这个方块：花草不进远景，免得在粗网格里变回整格方块。
pub(crate) fn seen_far(registry: &dyn BlockRegistry, id: BlockId) -> bool {
    registry.is_visible(id)
        && !registry
            .def(id)
            .is_some_and(|d| matches!(d.shape, Shape::Cross(_)))
}

pub(crate) fn mesh_cross(
    s: &Sampler,
    pos: BlockPos,
    local: [i32; 3],
    def: &BlockDef,
    out: &mut ChunkMesh,
) {
    let mesh = if def.translucent {
        &mut out.translucent
    } else {
        &mut out.opaque
    };
    if def
        .finish
        .tall
        .is_some_and(|t| mesh_tall(s, pos, local, t, mesh))
    {
        return;
    }
    let mut flags = 0;
    if def.waving {
        flags |= FLAG_WAVING;
    }
    if def.emission > 0 {
        flags |= FLAG_EMISSIVE;
    }
    let light = s.light(pos);
    let tint = s.tint.at(pos);
    for [from, to] in PLANES {
        let base = mesh.vertices.len() as u32;
        for (end, up) in [(from, 0.0), (to, 0.0), (to, 1.0), (from, 1.0)] {
            mesh.vertices.push(Vertex {
                pos: [
                    local[0] as f32 + end[0],
                    local[1] as f32 + up,
                    local[2] as f32 + end[1],
                ],
                uv: [end[0], up],
                face: LOOK_FACE,
                texture: def.textures[LOOK_FACE as usize],
                ao: 0,
                sky_light: (light.sky as u32 * 17) as u8,
                block_light: (light.block as u32 * 17) as u8,
                tint,
                flags,
            });
        }
        // 正反两种绕向各一遍，背面剔除下两面都看得见。
        let both = [0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2];
        mesh.indices.extend(both.map(|i| base + i));
    }
}
