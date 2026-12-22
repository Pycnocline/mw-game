//! 流体网格：表面高度随液位变化，四个顶角的高度取共用该角的同类流体格的平均，
//! 相邻格之间表面连续、不留缝，所以流体内部相邻面不需要输出。

use crate::block::{BlockId, AIR};
use crate::coords::{BlockPos, ChunkPos, Face};
use crate::face::Sampler;
use crate::fluid::{drift, level_height, lifts_surface, SOURCE_HEIGHT};
use crate::fluid_def::FluidInfo;
use crate::mesh::{ChunkMesh, MeshData, Vertex, FLAG_EMISSIVE, FLAG_LIQUID_SURFACE};
use crate::world::BlockAccess;

/// `home` 这个区块看到的 `pos`，还没载入时为 `None`。邻区块按 [`crate::CoarseView`] 读作空气时，
/// 这里仍读真实方块。
fn seen(s: &Sampler, pos: BlockPos, home: ChunkPos) -> Option<BlockId> {
    match s.block(pos) {
        AIR if pos.chunk() != home => s.world.real_block(pos),
        id => Some(id),
    }
}

fn same(s: &Sampler, pos: BlockPos, home: ChunkPos, kind: u8) -> Option<FluidInfo> {
    let id = seen(s, pos, home)?;
    s.registry.fluid(id).filter(|f| f.kind == kind)
}

/// 正上方压着会让液面贴上去的方块。
fn covered(s: &Sampler, pos: BlockPos, home: ChunkPos) -> bool {
    let above = seen(s, pos.offset([0, 1, 0]), home).unwrap_or(AIR);
    lifts_surface(s.registry, above)
}

/// (cx, cz) 角四周的水都压在透明方块底下：这个角贴到方块底。只要有一格露天或在流动，就照常画，
/// 相邻两格算出来总是一样高，不会裂开。
fn pressed(s: &Sampler, pos: BlockPos, info: FluidInfo, cx: i32, cz: i32) -> bool {
    let home = pos.chunk();
    let (sx, sz) = (2 * cx - 1, 2 * cz - 1);
    [[0, 0], [sx, 0], [0, sz], [sx, sz]].into_iter().all(|d| {
        let p = pos.offset([d[0], 0, d[1]]);
        same(s, p, home, info.kind).is_none_or(|f| {
            same(s, p.offset([0, 1, 0]), home, info.kind).is_some()
                || (level_height(f.level) >= SOURCE_HEIGHT && covered(s, p, home))
        })
    })
}

/// 顶面在 (cx, cz) 角（0 或 1）的高度。
fn corner_height(s: &Sampler, pos: BlockPos, info: FluidInfo, cx: i32, cz: i32) -> f32 {
    let home = pos.chunk();
    let (sx, sz) = (2 * cx - 1, 2 * cz - 1);
    let (mut sum, mut n) = (0.0, 0);
    for d in [[0, 0], [sx, 0], [0, sz], [sx, sz]] {
        let p = pos.offset([d[0], 0, d[1]]);
        if let Some(f) = same(s, p, home, info.kind) {
            if same(s, p.offset([0, 1, 0]), home, info.kind).is_some() {
                return 1.0;
            }
            sum += level_height(f.level);
            n += 1;
        }
    }
    sum / n.max(1) as f32
}

/// 按 [`seen`] 回答的世界：粗细交接处照样看见对面真实的水，流向才不会在边界上乱指。
struct Seen<'a, 'b>(&'a Sampler<'b>, ChunkPos);

impl BlockAccess for Seen<'_, '_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        seen(self.0, pos, self.1)
    }
}

/// 顶面在 (cx, cz) 角往哪边流、多快：共用这个角的同类流体格的 [`drift`] 取平均，流向因此连续。
fn corner_flow(s: &Sampler, pos: BlockPos, info: FluidInfo, cx: i32, cz: i32) -> [f32; 2] {
    let home = pos.chunk();
    let (mut sum, mut n) = ([0.; 2], 0);
    for (dx, dz) in [(-1, -1), (0, -1), (-1, 0), (0, 0)] {
        let p = pos.offset([cx + dx, 0, cz + dz]);
        if same(s, p, home, info.kind).is_some() {
            let [x, z] = drift(&Seen(s, home), s.registry, p);
            sum = [sum[0] + x, sum[1] + z];
            n += 1;
        }
    }
    sum.map(|v| v / n.max(1) as f32)
}

pub(crate) fn mesh_cell(
    s: &Sampler,
    pos: BlockPos,
    local: [i32; 3],
    info: FluidInfo,
    out: &mut ChunkMesh,
) {
    let Some(kind) = s.registry.fluid_kind(info.kind) else {
        return;
    };
    let home = pos.chunk();
    let corners = [[0, 0], [1, 0], [0, 1], [1, 1]];
    let under = covered(s, pos, home);
    let pressed = corners.map(|[cx, cz]| under && pressed(s, pos, info, cx, cz));
    let heights = std::array::from_fn::<_, 4, _>(|k| match (pressed[k], corners[k]) {
        (true, _) => 1.0,
        (false, [cx, cz]) => corner_height(s, pos, info, cx, cz),
    });
    let corner = |cx: i32, cz: i32| (cx + 2 * cz) as usize;
    let mesh: &mut MeshData = if kind.translucent {
        &mut out.translucent
    } else {
        &mut out.opaque
    };
    let mut flags = 0;
    if kind.emission > 0 {
        flags |= FLAG_EMISSIVE;
    }
    let tint = s.tint.at(pos);
    for (fi, &face) in Face::ALL.iter().enumerate() {
        let front = pos.neighbor(face);
        let n = match seen(s, front, home) {
            Some(n) => n,
            None if matches!(face, Face::PosY | Face::NegY) => AIR,
            // 加载范围的边上不画侧面：那边多半还是水，画了就是立在海面上的一道黑线。
            None => continue,
        };
        if s.registry.is_opaque(n) || same(s, front, home, info.kind).is_some() {
            continue;
        }
        let l = s.light(front);
        let (sky, block) = ((l.sky as u32 * 17) as u8, (l.block as u32 * 17) as u8);
        let (nrm, u, v) = face.axes();
        let base = mesh.vertices.len() as u32;
        for (du, dv) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
            let mut c = [0i32; 3];
            for a in 0..3 {
                c[a] = (if nrm[a] > 0 { 1 } else { 0 }) * nrm[a].abs() + u[a] * du + v[a] * dv;
            }
            let top = match c[1] {
                1 => heights[corner(c[0], c[2])],
                _ => 0.0,
            };
            // 贴着方块底的角不起伏，也不往下让，当作普通的面画。
            let fl = if face == Face::PosY && !pressed[corner(c[0], c[2])] {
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
                uv: match face {
                    Face::PosY => corner_flow(s, pos, info, c[0], c[2]),
                    Face::NegY => [du as f32, dv as f32],
                    _ => [du as f32, top],
                },
                face: fi as u8,
                texture: kind.texture,
                ao: 0,
                sky_light: sky,
                block_light: block,
                tint,
                flags: fl,
            });
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }
}
