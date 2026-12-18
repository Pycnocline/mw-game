//! 网格化：把区块变成纯顶点数据，不含任何图形库类型。

use crate::block::{BlockId, BlockRegistry};
use crate::coords::{BlockPos, ChunkPos, Face, CHUNK_SIZE};
use crate::world::BlockAccess;

/// 顶点标志：随风摆动（植物）。
pub const FLAG_WAVING: u8 = 1;
/// 顶点标志：液体上表面。
pub const FLAG_LIQUID_SURFACE: u8 = 2;
/// 顶点标志：自发光方块，不受环境明暗影响。
pub const FLAG_EMISSIVE: u8 = 4;

/// 顶点。位置为相对区块原点的局部坐标，渲染器用区块原点平移。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub pos: [f32; 3],
    /// 贴图坐标，0..1，按面内两轴给出。
    pub uv: [f32; 2],
    /// 面的下标，同 [`Face::ALL`]，可由渲染器换算法线与明暗。
    pub face: u8,
    /// 逻辑纹理槽位。
    pub texture: u16,
    /// 环境遮蔽等级：0 无遮蔽，3 最暗。
    pub ao: u8,
    /// 天光，0..=255，已在面角四格间平滑。
    pub sky_light: u8,
    /// 方块光，0..=255，已平滑。
    pub block_light: u8,
    /// 标志位，见 `FLAG_*`。
    pub flags: u8,
}

/// 一个区块的网格。索引为三角形列表，逆时针为正面。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl MeshData {
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }
}

/// 一个区块的两组网格：不透明先画，半透明关闭深度写入后由远到近画。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChunkMesh {
    pub opaque: MeshData,
    pub translucent: MeshData,
}

/// 网格生成器接口，可换成合并面等实现而不影响调用方。
pub trait ChunkMesher {
    /// 生成 `chunk` 的网格。邻接区块未加载时按空气处理，加载后应重建。
    fn mesh(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        chunk: ChunkPos,
    ) -> ChunkMesh;
}

/// 逐面剔除加环境遮蔽与平滑光照。只生成与透明方块或空气相邻的面。
#[derive(Clone, Copy, Debug, Default)]
pub struct FaceCullMesher;

impl ChunkMesher for FaceCullMesher {
    fn mesh(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        chunk: ChunkPos,
    ) -> ChunkMesh {
        let mut out = ChunkMesh::default();
        let origin = chunk.origin();
        let at = |p: BlockPos| world.block(p).unwrap_or(BlockId(0));
        for y in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    let pos = origin.offset([x, y, z]);
                    let id = at(pos);
                    if !registry.is_visible(id) {
                        continue;
                    }
                    let translucent = registry.is_translucent(id);
                    for (fi, &face) in Face::ALL.iter().enumerate() {
                        let n = at(pos.neighbor(face));
                        if registry.is_opaque(n) || (translucent && n == id) {
                            continue;
                        }
                        let mut flags = 0;
                        if registry.is_waving(id) {
                            flags |= FLAG_WAVING;
                        }
                        if registry.is_liquid(id) && face == Face::PosY {
                            flags |= FLAG_LIQUID_SURFACE;
                        }
                        if registry.emission(id) > 0 {
                            flags |= FLAG_EMISSIVE;
                        }
                        let texture = registry.def(id).map_or(0, |d| d.textures[fi]);
                        let target = if translucent {
                            &mut out.translucent
                        } else {
                            &mut out.opaque
                        };
                        let ctx = FaceCtx {
                            world,
                            registry,
                            at: &at,
                            pos,
                            local: [x, y, z],
                            face,
                            face_index: fi as u8,
                            texture,
                            flags,
                        };
                        add_face(target, &ctx);
                    }
                }
            }
        }
        out
    }
}

struct FaceCtx<'a> {
    world: &'a dyn BlockAccess,
    registry: &'a dyn BlockRegistry,
    at: &'a dyn Fn(BlockPos) -> BlockId,
    pos: BlockPos,
    local: [i32; 3],
    face: Face,
    face_index: u8,
    texture: u16,
    flags: u8,
}

fn add_face(mesh: &mut MeshData, c: &FaceCtx) {
    let (n, u, v) = c.face.axes();
    let front = c.pos.offset(n);
    let base = mesh.vertices.len() as u32;
    let mut ao = [0u8; 4];
    for (k, (du, dv)) in [(0, 0), (1, 0), (1, 1), (0, 1)].into_iter().enumerate() {
        let (su, sv) = (2 * du - 1, 2 * dv - 1);
        let cell = |a: i32, b: i32| {
            front.offset([
                u[0] * a + v[0] * b,
                u[1] * a + v[1] * b,
                u[2] * a + v[2] * b,
            ])
        };
        let occ = |p: BlockPos| c.registry.is_opaque((c.at)(p)) as u8;
        let (s1, s2, corner) = (occ(cell(su, 0)), occ(cell(0, sv)), occ(cell(su, sv)));
        ao[k] = if s1 + s2 == 2 { 3 } else { s1 + s2 + corner };
        // 光照取面前四格的平均，不透明格不计。
        let (mut sky, mut blk, mut cnt) = (0u32, 0u32, 0u32);
        for p in [front, cell(su, 0), cell(0, sv), cell(su, sv)] {
            if !c.registry.is_opaque((c.at)(p)) {
                let l = c.world.light(p);
                sky += l.sky as u32;
                blk += l.block as u32;
                cnt += 1;
            }
        }
        let cnt = cnt.max(1);
        let mut p = [0f32; 3];
        for a in 0..3 {
            let along_n = if n[a] > 0 { 1 } else { 0 } * n[a].abs();
            p[a] = (c.local[a] + along_n + u[a] * du + v[a] * dv) as f32;
        }
        mesh.vertices.push(Vertex {
            pos: p,
            uv: [du as f32, dv as f32],
            face: c.face_index,
            texture: c.texture,
            ao: ao[k],
            sky_light: (sky * 17 / cnt) as u8,
            block_light: (blk * 17 / cnt) as u8,
            flags: c.flags,
        });
    }
    // 沿遮蔽差异较小的对角线切分，避免明暗出现折痕。
    let quad = if ao[0] + ao[2] > ao[1] + ao[3] {
        [1, 2, 3, 1, 3, 0]
    } else {
        [0, 1, 2, 0, 2, 3]
    };
    mesh.indices.extend(quad.iter().map(|i| base + i));
}
