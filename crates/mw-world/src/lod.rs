//! 远处区块的粗网格：把 `step`³ 个方块并成一个粗格，让远景用很少的面也能看出地形轮廓。
//!
//! 粗格取格内出现最多的可见方块；粗格之间按与细网格相同的规则剔除面，
//! 同一层里纹理与光照相同的相邻粗面合成一个矩形。
//! 输出的坐标与细网格一致（相对区块原点，单位为方块），渲染器无需区分。粗网格不算环境遮蔽，也不画植物摆动和不规则形状，近处换回细网格即可。

use std::collections::HashMap;

use crate::block::{BlockId, BlockRegistry, AIR, WHITE};
use crate::coords::{BlockPos, ChunkPos, Face, CHUNK_SIZE};
use crate::face::{emit_quad, FaceInfo};
use crate::finish::{face_texture, MeshDetail};
use crate::mesh::{ChunkMesh, ChunkMesher, FLAG_EMISSIVE, FLAG_LIQUID_SURFACE};
use crate::world::BlockAccess;
use crate::{lod_lid, lod_liquid};

/// 一次网格生成里已算出的粗格代表方块。每个粗格会被它自己和六个邻居反复查询。
#[derive(Default)]
struct Votes {
    /// 补柱之后的代表方块。
    cell: HashMap<[i32; 3], BlockId>,
    /// 只投票、不补柱的结果，和格里看得见的方块数。
    raw: HashMap<[i32; 3], (BlockId, u32)>,
}

const CROWN_PILLAR: i32 = 2; // 树冠下面最多补几格柱子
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
        let (id, filled) = self.raw_vote(world, registry, cache, cell);
        if id != AIR {
            return id;
        }
        if let Some(trunk) = crate::lod_trunk::under_crown(self.step, world, registry, cell) {
            return trunk;
        }
        for up in 1..=CROWN_PILLAR {
            let (above, _) =
                self.raw_vote(world, registry, cache, [cell[0], cell[1] + up, cell[2]]);
            if above == AIR {
                continue;
            }
            let foliage = registry.def(above).is_some_and(|d| d.waving);
            if foliage {
                return above;
            }
            break;
        }
        // 贯穿整格的至少有一条边那么多块，空格子不用细看。
        let worth = filled >= self.step as u32;
        let thin = worth.then(|| crate::lod_thin::within(self.step, world, registry, cell));
        thin.flatten().unwrap_or(AIR)
    }

    fn raw_vote(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        cache: &mut Votes,
        cell: [i32; 3],
    ) -> (BlockId, u32) {
        if let Some(&id) = cache.raw.get(&cell) {
            return id;
        }
        let id = self.vote(world, registry, cell);
        cache.raw.insert(cell, id);
        id
    }

    /// 单格投票。空气也参与投票：可见方块的总数多于空气（平票算可见）才是实心，
    /// 实心时取出现最多的可见方块，同数取露在上面的，再同取编号小的。这样地表最多抬高半个粗格，不会凭空长出沙脊。
    fn vote(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        cell: [i32; 3],
    ) -> (BlockId, u32) {
        let s = self.step;
        // 每种方块的格数，和它在格里最高出现在哪层。
        let mut counts: HashMap<BlockId, (u32, i32)> = HashMap::new();
        for k in 0..s * s * s {
            let (dx, dz, dy) = (k % s, k / s % s, k / (s * s));
            let p = BlockPos::new(cell[0] * s + dx, cell[1] * s + dy, cell[2] * s + dz);
            let id = crate::lod_trunk::seen_at(world, registry, p);
            if crate::cross_mesh::seen_far(registry, id) {
                let (n, top) = counts.entry(id).or_insert((0, dy));
                (*n, *top) = (*n + 1, dy);
            }
        }
        let solid: u32 = counts.values().map(|(n, _)| n).sum();
        if (s * s * s) as u32 > 2 * solid {
            return (AIR, solid);
        }
        let most = counts
            .into_iter()
            .max_by_key(|&(id, (n, top))| (n, top, std::cmp::Reverse(id.0)))
            .map_or(AIR, |(id, _)| id);
        (lod_lid::shown(s, world, registry, cell, most), solid)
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
        let liquid = registry.is_liquid(id);
        if liquid && nv[1] == 0 && lod_liquid::unloaded(world, nb, self.step) {
            return None;
        }
        // 水和盖在水上的冰都要与细网格同高。
        let sunk = liquid || (translucent && lod_lid::is_lid(self.step, world, registry, cell, id));
        let above = [cell[0], cell[1] + 1, cell[2]];
        let surface = match face {
            Face::PosY => sunk,
            Face::NegY => false,
            _ => sunk && self.cell_block(world, registry, cache, above) != id,
        };
        let drop = if surface {
            lod_liquid::drop(world, cell, id, self.step)
        } else {
            0
        };
        let mut info = face_info(world, registry, id, cell, face, self.step);
        let seen = crate::lod_surface::shown(self.step, world, registry, cell, face, id);
        info.texture = face_texture(registry, seen, face, || {
            self.cell_block(world, registry, cache, [nb[0], nb[1] - 1, nb[2]])
        });
        // 压在冰下的液面不起伏，与细网格一致。
        info.flags &= lod_lid::calm(registry, nid);
        Some((info, translucent, drop))
    }
}

/// 粗格某个面的属性。
fn face_info(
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
