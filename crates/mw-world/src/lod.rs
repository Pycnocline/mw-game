//! 远处区块的粗网格：把 `step`³ 个方块并成一个粗格，让远景用很少的面也能看出地形轮廓。
//!
//! 粗格取格内出现最多的可见方块；粗格之间按与细网格相同的规则剔除面，
//! 同一层里纹理与光照相同的相邻粗面合成一个矩形。
//! 输出的坐标与细网格一致（相对区块原点，单位为方块），渲染器无需区分。粗网格不算环境遮蔽，也不画植物摆动和不规则形状，近处换回细网格即可。

use crate::block::{BlockRegistry, AIR};
use crate::coords::{ChunkPos, Face, CHUNK_SIZE};
use crate::face::{emit_quad, inner_leaf, FaceInfo};
use crate::finish::{far_texture, MeshDetail};
use crate::lod_face::face_info;
use crate::lod_near::Near;
use crate::lod_votes::Votes;
use crate::mesh::{ChunkMesh, ChunkMesher};
use crate::world::BlockAccess;
use crate::{lod_lid, lod_liquid};
use mw_coord::{coord, Coord};

const MAX: usize = CHUNK_SIZE as usize; // 粗格最多每边 16 个（step=1）

/// 一格的面信息、是否半透明，以及顶面要下沉的方块数（让粗网格的水面与细网格同高）。
type Cell = Option<(FaceInfo, bool, u8)>;

/// 粗网格生成器。`step` 必须是能整除区块边长的 2 的幂（2、4、8）；1 等价于不合并。
#[derive(Clone, Copy, Debug)]
pub struct LodMesher {
    step: i32,
}

impl LodMesher {
    /// 创建生成器；`step` 超出范围时取最接近的合法值。
    pub fn new(step: i32) -> LodMesher {
        let s = step.clamp(1, CHUNK_SIZE);
        LodMesher {
            step: 1 << (31 - (s as u32).leading_zeros()),
        }
    }

    /// 粗格边长，单位为方块，2 的幂（2、4、8 等）。
    pub fn step(&self) -> i32 {
        self.step
    }
}

impl Default for LodMesher {
    fn default() -> Self {
        LodMesher::new(4)
    }
}

impl ChunkMesher for LodMesher {
    fn mesh_detail(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        chunk: ChunkPos,
        _detail: MeshDetail,
    ) -> ChunkMesh {
        let s = self.step;
        let n = (CHUNK_SIZE / s) as usize;
        let o = chunk.origin();
        let base = [o.x, o.y, o.z].map(|v| v.div_euclid(coord(s)));
        let mut out = ChunkMesh::default();
        let near = Near::new(world, registry, chunk);
        if near.buried(chunk) {
            return out;
        }
        let mut votes = Votes::new(&near, s, base);
        for face in Face::ALL {
            let (nv, u, v) = face.axes();
            let axis = |d: [i32; 3]| d.iter().position(|&c| c != 0).unwrap();
            let (an, au, av) = (axis(nv), axis(u), axis(v));
            for layer in 0..n {
                let mut mask: [[Cell; MAX]; MAX] = [[None; MAX]; MAX];
                for (j, row) in mask.iter_mut().enumerate().take(n) {
                    for (i, slot) in row.iter_mut().enumerate().take(n) {
                        let mut c = [0i32; 3];
                        (c[an], c[au], c[av]) = (layer as i32, i as i32, j as i32);
                        let cell = mw_coord::shift(base, c);
                        *slot = self.face_cell(&near, &mut votes, cell, face);
                    }
                }
                for j in 0..n {
                    for i in 0..n {
                        let Some((info, translucent, drop)) = mask[j][i] else {
                            continue;
                        };
                        let (mut w, mut h) = (1, 1);
                        while i + w < n && mask[j][i + w] == Some((info, translucent, drop)) {
                            w += 1;
                        }
                        while j + h < n
                            && (0..w).all(|k| mask[j + h][i + k] == Some((info, translucent, drop)))
                        {
                            h += 1;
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
                        let first = target.vertices.len();
                        emit_quad(target, c, face, &info, w as i32, h as i32);
                        let heights = target.vertices[first..].iter().map(|v| v.pos[1]);
                        let edge = heights.fold(f32::MIN, f32::max);
                        for vert in &mut target.vertices[first..] {
                            let upper = vert.pos[1] >= edge;
                            vert.pos = vert.pos.map(|x| x * s as f32);
                            vert.uv = vert.uv.map(|x| x * s as f32);
                            if upper {
                                vert.pos[1] -= f32::from(drop);
                            }
                        }
                    }
                }
            }
        }
        out
    }
}

impl LodMesher {
    /// 粗格 `cell` 朝 `face` 的面；被遮住或是空气则为 `None`。
    fn face_cell(&self, near: &Near, votes: &mut Votes, cell: [Coord; 3], face: Face) -> Cell {
        let (world, registry) = (near.world, near.registry);
        let id = votes.cell(cell);
        if id == AIR {
            return None;
        }
        let (nv, _, _) = face.axes();
        let nb = [
            cell[0] + coord(nv[0]),
            cell[1] + coord(nv[1]),
            cell[2] + coord(nv[2]),
        ];
        let nid = votes.cell(nb);
        let translucent = registry.is_translucent(id);
        if registry.is_opaque(nid) || (translucent && nid == id) {
            return None;
        }
        let liquid = registry.is_liquid(id);
        if liquid && nv[1] == 0 && lod_liquid::unloaded(world, nb, self.step) {
            return None;
        }
        // 水和盖在水上的冰都要与细网格同高。
        let sunk = liquid || (translucent && lod_lid::is_lid(self.step, near, cell, id));
        let above = [cell[0], cell[1] + 1, cell[2]];
        let surface = match face {
            Face::PosY => sunk,
            Face::NegY => false,
            _ => sunk && votes.cell(above) != id,
        };
        let drop = if surface {
            lod_liquid::drop(near, cell, id, self.step)
        } else {
            0
        };
        let mut info = face_info(near, id, cell, face, self.step);
        let seen = crate::lod_surface::shown(self.step, near, cell, face, id);
        info.texture = far_texture(registry, seen, face, || {
            votes.cell([nb[0], nb[1] - 1, nb[2]])
        });
        // 压在冰下的液面不起伏，与细网格一致。
        info.flags &= lod_lid::calm(registry, nid);
        let bushy = |id| registry.def(id).is_some_and(|d| d.finish.bushy.is_some());
        info.flags |= inner_leaf(bushy(id) && bushy(nid), registry.emission(id) > 0);
        Some((info, translucent, drop))
    }
}
