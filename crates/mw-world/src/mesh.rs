//! 网格化：把区块变成纯顶点数据，不含任何图形库类型。

use crate::block::{BlockId, BlockRegistry};
use crate::coords::{BlockPos, ChunkPos, Face, CHUNK_SIZE};
use crate::world::BlockAccess;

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
    /// 环境遮蔽等级，0 最暗，3 无遮蔽。
    pub ao: u8,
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

/// 网格生成器接口，可换成合并面等实现而不影响调用方。
pub trait ChunkMesher {
    /// 生成 `chunk` 的网格。邻接区块未加载时按空气处理，加载后应重建。
    fn mesh(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        chunk: ChunkPos,
    ) -> MeshData;
}

/// 逐面剔除加环境遮蔽。只生成与透明方块或空气相邻的面。
#[derive(Clone, Copy, Debug, Default)]
pub struct FaceCullMesher;

impl ChunkMesher for FaceCullMesher {
    fn mesh(
        &self,
        world: &dyn BlockAccess,
        registry: &dyn BlockRegistry,
        chunk: ChunkPos,
    ) -> MeshData {
        let mut mesh = MeshData::default();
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
                    for (fi, &face) in Face::ALL.iter().enumerate() {
                        let n = at(pos.neighbor(face));
                        if registry.is_opaque(n)
                            || (n == id && !registry.is_opaque(id) && registry.is_visible(n))
                        {
                            continue;
                        }
                        let tex = registry.def(id).map_or(0, |d| d.textures[fi]);
                        add_face(
                            &mut mesh,
                            registry,
                            &at,
                            pos,
                            [x, y, z],
                            face,
                            fi as u8,
                            tex,
                        );
                    }
                }
            }
        }
        mesh
    }
}

#[allow(clippy::too_many_arguments)]
fn add_face(
    mesh: &mut MeshData,
    registry: &dyn BlockRegistry,
    at: &dyn Fn(BlockPos) -> BlockId,
    pos: BlockPos,
    local: [i32; 3],
    face: Face,
    face_index: u8,
    texture: u16,
) {
    let (n, u, v) = face.axes();
    let front = pos.offset(n);
    let mut ao = [0u8; 4];
    let base = mesh.vertices.len() as u32;
    for (k, (du, dv)) in [(0, 0), (1, 0), (1, 1), (0, 1)].into_iter().enumerate() {
        let (su, sv) = (2 * du - 1, 2 * dv - 1);
        let occ = |a: i32, b: i32| {
            let p = front.offset([
                u[0] * a + v[0] * b,
                u[1] * a + v[1] * b,
                u[2] * a + v[2] * b,
            ]);
            registry.is_opaque(at(p)) as u8
        };
        let (s1, s2, c) = (occ(su, 0), occ(0, sv), occ(su, sv));
        ao[k] = if s1 + s2 == 2 { 0 } else { 3 - (s1 + s2 + c) };
        let mut p = [0f32; 3];
        for a in 0..3 {
            let along_n = if n[a] > 0 { 1 } else { 0 } * n[a].abs();
            p[a] = (local[a] + along_n + u[a] * du + v[a] * dv) as f32;
        }
        mesh.vertices.push(Vertex {
            pos: p,
            uv: [du as f32, dv as f32],
            face: face_index,
            texture,
            ao: ao[k],
        });
    }
    // 沿遮蔽差异较小的对角线切分，避免明暗出现折痕。
    let quad = if ao[0] + ao[2] < ao[1] + ao[3] {
        [1, 2, 3, 1, 3, 0]
    } else {
        [0, 1, 2, 0, 2, 3]
    };
    mesh.indices.extend(quad.iter().map(|i| base + i));
}
