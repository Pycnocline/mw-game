//! 不走整格面网格的方块（流体，以及盒子拼成的半砖、楼梯等）逐格输出，只走名单里的格子。

use crate::coords::ChunkPos;
use crate::cross_mesh::mesh_cross;
use crate::face::Sampler;
use crate::fluid_mesh::mesh_cell;
use crate::look::class;
use crate::mesh::ChunkMesh;
use crate::shape_mesh::mesh_boxes;
use crate::state::Shape;

/// 把 `s` 所在区块 `chunk` 里的特殊形状方块输出到 `out`。
pub fn mesh_special(s: &Sampler, chunk: ChunkPos, out: &mut ChunkMesh) {
    let origin = chunk.origin();
    for local in s.masks.cells(class::SPECIAL) {
        let pos = origin.offset(local);
        let id = s.block(pos);
        if let Some(info) = s.registry.fluid(id) {
            mesh_cell(s, pos, local, info, out);
            // 含水植物：水面照常，再立起植物的面片。
            if let Some(def) = s.registry.def(id) {
                if matches!(def.shape, Shape::Cross(_)) {
                    mesh_cross(s, pos, local, def, out);
                }
            }
        } else {
            mesh_boxes(s, pos, local, id, out);
        }
    }
}
