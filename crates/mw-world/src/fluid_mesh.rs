//! 流体网格：表面高度随液位变化，四个顶角的高度取共用该角的同类流体格的平均，
//! 相邻格之间表面连续、不留缝，所以流体内部相邻面不需要输出。

use crate::coords::{BlockPos, ChunkPos, Face, CHUNK_SIZE};
use crate::face::Sampler;
use crate::fluid::level_height;
use crate::fluid_def::FluidInfo;
use crate::mesh::{ChunkMesh, MeshData, Vertex, FLAG_EMISSIVE, FLAG_LIQUID_SURFACE};

/// 给出区块里所有流体格的网格，半透明流体进半透明组，其余进不透明组。
pub fn mesh_fluids(s: &Sampler, chunk: ChunkPos, out: &mut ChunkMesh) {
    let origin = chunk.origin();
    for y in 0..CHUNK_SIZE {
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let pos = origin.offset([x, y, z]);
                if let Some(info) = s.registry.fluid(s.block(pos)) {
                    mesh_cell(s, pos, [x, y, z], info, out);
                }
            }
        }
    }
}

fn same(s: &Sampler, pos: BlockPos, kind: u8) -> Option<FluidInfo> {
    s.registry.fluid(s.block(pos)).filter(|f| f.kind == kind)
}

/// 顶面在 (cx, cz) 角（0 或 1）的高度。
fn corner_height(s: &Sampler, pos: BlockPos, info: FluidInfo, cx: i32, cz: i32) -> f32 {
    let (sx, sz) = (2 * cx - 1, 2 * cz - 1);
    let (mut sum, mut n) = (0.0, 0);
    for d in [[0, 0], [sx, 0], [0, sz], [sx, sz]] {
        let p = pos.offset([d[0], 0, d[1]]);
        if let Some(f) = same(s, p, info.kind) {
            if same(s, p.offset([0, 1, 0]), info.kind).is_some() {
                return 1.0;
            }
            sum += level_height(f.level);
            n += 1;
        }
    }
    sum / n.max(1) as f32
}

fn mesh_cell(s: &Sampler, pos: BlockPos, local: [i32; 3], info: FluidInfo, out: &mut ChunkMesh) {
    let Some(kind) = s.registry.fluid_kind(info.kind) else {
        return;
    };
    let heights =
        [[0, 0], [1, 0], [0, 1], [1, 1]].map(|[cx, cz]| corner_height(s, pos, info, cx, cz));
    let h = |cx: i32, cz: i32| heights[(cx + 2 * cz) as usize];
    let mesh: &mut MeshData = if kind.translucent {
        &mut out.translucent
    } else {
        &mut out.opaque
    };
    let mut flags = 0;
    if kind.emission > 0 {
        flags |= FLAG_EMISSIVE;
    }
    for (fi, &face) in Face::ALL.iter().enumerate() {
        let front = pos.neighbor(face);
        let n = s.block(front);
        if s.registry.is_opaque(n) || same(s, front, info.kind).is_some() {
            continue;
        }
        let l = s.world.light(front);
        let (sky, block) = ((l.sky as u32 * 17) as u8, (l.block as u32 * 17) as u8);
        let (nrm, u, v) = face.axes();
        let base = mesh.vertices.len() as u32;
        for (du, dv) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
            let mut c = [0i32; 3];
            for a in 0..3 {
                c[a] = (if nrm[a] > 0 { 1 } else { 0 }) * nrm[a].abs() + u[a] * du + v[a] * dv;
            }
            let top = if face == Face::NegY {
                0.0
            } else if c[1] == 1 {
                h(c[0], c[2])
            } else {
                0.0
            };
            let fl = if face == Face::PosY {
                flags | FLAG_LIQUID_SURFACE
            } else {
                flags
            };
            mesh.vertices.push(Vertex {
                pos: [
                    (local[0] + c[0]) as f32,
                    local[1] as f32 + top,
                    (local[2] + c[2]) as f32,
                ],
                uv: [
                    du as f32,
                    if face == Face::PosY || face == Face::NegY {
                        dv as f32
                    } else {
                        top
                    },
                ],
                face: fi as u8,
                texture: kind.texture,
                ao: 0,
                sky_light: sky,
                block_light: block,
                flags: fl,
            });
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }
}
