//! 不走整格面网格的方块（流体，以及盒子拼成的半砖、楼梯等）在区块里统一扫一遍。

use crate::coords::{ChunkPos, CHUNK_SIZE};
use crate::cross_mesh::mesh_cross;
use crate::face::Sampler;
use crate::fluid_mesh::mesh_cell;
use crate::mesh::ChunkMesh;
use crate::shape_mesh::mesh_boxes;
use crate::state::Shape;

/// 把区块里的特殊形状方块输出到 `out`。
pub fn mesh_special(s: &Sampler, chunk: ChunkPos, out: &mut ChunkMesh) {
    let origin = chunk.origin();
    for y in 0..CHUNK_SIZE {
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let pos = origin.offset([x, y, z]);
                let id = s.block(pos);
                if let Some(info) = s.registry.fluid(id) {
                    mesh_cell(s, pos, [x, y, z], info, out);
                    // 含水植物：水面照常，再立起植物的面片。
                    if let Some(def) = s.registry.def(id) {
                        if matches!(def.shape, Shape::Cross(_)) {
                            mesh_cross(s, pos, [x, y, z], def, out);
                        }
                    }
                } else if s.registry.is_partial(id) {
                    mesh_boxes(s, pos, [x, y, z], id, out);
                }
            }
        }
    }
}
