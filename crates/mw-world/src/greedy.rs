//! 合并面网格：同一方向、同一层里属性相同的相邻面合成一个矩形。
//! 四角遮蔽与光照不一致的面不合并，保证画面与逐面网格一致。

use crate::block::BlockRegistry;
use crate::bushy::mesh_bushy;
use crate::coords::{ChunkPos, Face, CHUNK_SIZE};
use crate::cover::mesh_cover;
use crate::face::{emit_quad, FaceInfo, Sampler};
use crate::finish::MeshDetail;
use crate::mesh::{ChunkMesh, ChunkMesher};
use crate::special::mesh_special;
use crate::world::BlockAccess;

const S: usize = CHUNK_SIZE as usize;

#[derive(Clone, Copy, Debug, Default)]
pub struct GreedyMesher;

/// 一格的面信息，并记录是否半透明（决定输出到哪一组）。
type Cell = Option<(FaceInfo, bool)>;

impl ChunkMesher for GreedyMesher {
    fn mesh_detail(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        chunk: ChunkPos,
        detail: MeshDetail,
    ) -> ChunkMesh {
        let mut out = ChunkMesh::default();
        let s = Sampler::new(world, registry, chunk).with_detail(detail);
        let origin = chunk.origin();
        for face in Face::ALL {
            let (n, u, v) = face.axes();
            let axis = |d: [i32; 3]| d.iter().position(|&c| c != 0).unwrap();
            let (an, au, av) = (axis(n), axis(u), axis(v));
            for layer in 0..S {
                let mut mask: [[Cell; S]; S] = [[None; S]; S];
                for (j, row) in mask.iter_mut().enumerate() {
                    for (i, cell) in row.iter_mut().enumerate() {
                        let mut c = [0i32; 3];
                        (c[an], c[au], c[av]) = (layer as i32, i as i32, j as i32);
                        let pos = origin.offset(c);
                        let id = s.block(pos);
                        *cell = s
                            .face_info_for(pos, id, face)
                            .map(|f| (f, registry.is_translucent(id)));
                    }
                }
                for j in 0..S {
                    for i in 0..S {
                        let Some((info, translucent)) = mask[j][i] else {
                            continue;
                        };
                        let (mut w, mut h) = (1, 1);
                        if info.uniform() {
                            while i + w < S && mask[j][i + w] == Some((info, translucent)) {
                                w += 1;
                            }
                            while j + h < S
                                && (0..w).all(|k| mask[j + h][i + k] == Some((info, translucent)))
                            {
                                h += 1;
                            }
                        }
                        for row in mask.iter_mut().skip(j).take(h) {
                            row.iter_mut().skip(i).take(w).for_each(|c| *c = None);
                        }
                        let mut c = [0i32; 3];
                        (c[an], c[au], c[av]) = (layer as i32, i as i32, j as i32);
                        let target = if translucent {
                            &mut out.translucent
                        } else {
                            &mut out.opaque
                        };
                        emit_quad(target, c, face, &info, w as i32, h as i32);
                    }
                }
            }
        }
        mesh_special(&s, chunk, &mut out);
        if detail.bushy_leaves {
            mesh_bushy(&s, chunk, &mut out.opaque);
        }
        mesh_cover(&s, chunk, detail.cover, &mut out.opaque);
        out
    }
}
