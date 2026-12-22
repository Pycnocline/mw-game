//! 远处区块的粗网格：把 `step`³ 个方块并成一个粗格，让远景用很少的面也能看出地形轮廓。
//!
//! 粗格取格内出现最多的可见方块；粗格之间按与细网格相同的规则剔除面，
//! 同一层里纹理与光照相同的相邻粗面合成一个矩形。
//! 输出的坐标与细网格一致（相对区块原点，单位为方块），渲染器无需区分。
//! 粗网格不算环境遮蔽，也不画植物摆动和不规则形状，近处换回细网格即可。

use std::collections::HashMap;

use crate::block::{BlockId, BlockRegistry, AIR, WHITE};
use crate::coords::{BlockPos, ChunkPos, Face, CHUNK_SIZE};
use crate::face::{emit_quad, FaceInfo};
use crate::finish::{face_texture, MeshDetail};
use crate::mesh::{ChunkMesh, ChunkMesher, FLAG_EMISSIVE, FLAG_LIQUID_SURFACE};
use crate::world::BlockAccess;

/// 一次网格生成里已算出的粗格代表方块。每个粗格会被它自己和六个邻居反复查询。
#[derive(Default)]
struct Votes {
    /// 补柱之后的代表方块。
    cell: HashMap<[i32; 3], BlockId>,
    /// 只投票、不补柱的结果。
    raw: HashMap<[i32; 3], BlockId>,
}

const CROWN_PILLAR: i32 = 2; // 树冠下面最多补几格柱子
const MAX: usize = CHUNK_SIZE as usize; // 粗格最多每边 16 个（step=1）

/// 一格的面信息、是否半透明（决定输出到哪一组），以及顶面要下沉的方块数。
/// 液面不一定落在粗格的上沿，下沉量让粗网格的水面与细网格同高。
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

    pub fn step(&self) -> i32 {
        self.step
    }

    /// 粗格的代表方块：先投票；投出空气时，若正上方不远处是随风摆动的植被（树冠），
    /// 就用它代替，让树冠下面补出一根柱子，而不是悬在半空。柱子最多补 [`CROWN_PILLAR`] 格。
    fn cell_block(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        cache: &mut Votes,
        cell: [i32; 3],
    ) -> BlockId {
        if let Some(&id) = cache.cell.get(&cell) {
            return id;
        }
        let id = self.pillar_or_vote(world, registry, cache, cell);
        cache.cell.insert(cell, id);
        id
    }

    fn pillar_or_vote(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        cache: &mut Votes,
        cell: [i32; 3],
    ) -> BlockId {
        let id = self.raw_vote(world, registry, cache, cell);
        if id != AIR {
            return id;
        }
        if let Some(trunk) = crate::lod_trunk::under_crown(self.step, world, registry, cell) {
            return trunk;
        }
        for up in 1..=CROWN_PILLAR {
            let above = self.raw_vote(world, registry, cache, [cell[0], cell[1] + up, cell[2]]);
            if above == AIR {
                continue;
            }
            let foliage = registry.def(above).is_some_and(|d| d.waving);
            return if foliage { above } else { AIR };
        }
        AIR
    }

    fn raw_vote(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        cache: &mut Votes,
        cell: [i32; 3],
    ) -> BlockId {
        if let Some(&id) = cache.raw.get(&cell) {
            return id;
        }
        let id = self.vote(world, registry, cell);
        cache.raw.insert(cell, id);
        id
    }

    /// 单格投票。空气也参与投票：可见方块的总数多于空气（平票算可见）才是实心，
    /// 实心时取出现最多的可见方块，同数取编号小的。这样地表最多抬高半个粗格，不会凭空长出沙脊。
    fn vote(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        cell: [i32; 3],
    ) -> BlockId {
        let s = self.step;
        let mut counts: HashMap<BlockId, u32> = HashMap::new();
        for dy in 0..s {
            for dz in 0..s {
                for dx in 0..s {
                    let p = BlockPos::new(cell[0] * s + dx, cell[1] * s + dy, cell[2] * s + dz);
                    let id = crate::lod_trunk::seen_at(world, registry, p);
                    if crate::cross_mesh::seen_far(registry, id) {
                        *counts.entry(id).or_insert(0) += 1;
                    }
                }
            }
        }
        let solid: u32 = counts.values().sum();
        let air = (s * s * s) as u32 - solid;
        if air > solid {
            return AIR;
        }
        counts
            .into_iter()
            .max_by_key(|&(id, n)| (n, std::cmp::Reverse(id.0)))
            .map_or(AIR, |(id, _)| id)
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
        let base = [o.x.div_euclid(s), o.y.div_euclid(s), o.z.div_euclid(s)];
        let mut out = ChunkMesh::default();
        let mut cache = Votes::default();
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
                        let cell = [base[0] + c[0], base[1] + c[1], base[2] + c[2]];
                        *slot = self.face_cell(world, registry, &mut cache, cell, face);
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
                        for vert in &mut target.vertices[first..] {
                            vert.pos = vert.pos.map(|x| x * s as f32);
                            vert.uv = vert.uv.map(|x| x * s as f32);
                            vert.pos[1] -= f32::from(drop);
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
    fn face_cell(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        cache: &mut Votes,
        cell: [i32; 3],
        face: Face,
    ) -> Cell {
        let id = self.cell_block(world, registry, cache, cell);
        if id == AIR {
            return None;
        }
        let (nv, _, _) = face.axes();
        let nb = [cell[0] + nv[0], cell[1] + nv[1], cell[2] + nv[2]];
        let nid = self.cell_block(world, registry, cache, nb);
        let translucent = registry.is_translucent(id);
        if registry.is_opaque(nid) || (translucent && nid == id) {
            return None;
        }
        let drop = if face == Face::PosY && registry.is_liquid(id) {
            self.liquid_drop(world, cell, id)
        } else {
            0
        };
        let mut info = face_info(world, registry, id, cell, face, self.step);
        info.texture = face_texture(registry, id, face, || {
            self.cell_block(world, registry, cache, [nb[0], nb[1] - 1, nb[2]])
        });
        Some((info, translucent, drop))
    }

    /// 粗格里最高的同种液体格距格顶有几格：粗格顶面比真实液面高出的方块数。
    fn liquid_drop(&self, world: &dyn BlockAccess, cell: [i32; 3], id: BlockId) -> u8 {
        let s = self.step;
        for dy in (0..s).rev() {
            for dz in 0..s {
                for dx in 0..s {
                    let p = BlockPos::new(cell[0] * s + dx, cell[1] * s + dy, cell[2] * s + dz);
                    if world.block(p) == Some(id) {
                        return (s - 1 - dy) as u8;
                    }
                }
            }
        }
        0
    }
}

/// 粗格某个面的属性：光照取面外侧一格的中心位置。
fn face_info(
    world: &dyn BlockAccess,
    registry: &dyn BlockRegistry,
    id: BlockId,
    cell: [i32; 3],
    face: Face,
    s: i32,
) -> FaceInfo {
    let (nv, _, _) = face.axes();
    let mut p = [0; 3];
    for a in 0..3 {
        p[a] = match nv[a] {
            1 => cell[a] * s + s,
            -1 => cell[a] * s - 1,
            _ => cell[a] * s + s / 2,
        };
    }
    let light = world.light(BlockPos::new(p[0], p[1], p[2]));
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
