//! 盒子拼成的方块（半砖、楼梯）的网格。每个盒子的每个面单独判断：
//! 贴着格边界且被邻居整面遮住的面不输出，被同一方块里别的盒子挡住的面也不输出。

use crate::block::BlockId;
use crate::coords::{BlockPos, Face};
use crate::face::Sampler;
use crate::mesh::{ChunkMesh, Vertex, FLAG_EMISSIVE, FLAG_WAVING};
use crate::parts::{parts_boxes, PartBox};
use crate::state::{Aabb, Shape, UNITS};
use crate::tilt::Tilt;

/// 多盒模型的发光值达到这个等级才整体自发光（火把一类的明亮光源）；机器的微光不算。
const SELF_LIT_MIN: u8 = 12;

/// 另一个盒子是否整面盖住 `b` 的 `face` 面。
fn hidden_by(b: &Aabb, o: &Aabb, a: usize, u: usize, v: usize, positive: bool) -> bool {
    let touches = if positive {
        o.min[a] == b.max[a]
    } else {
        o.max[a] == b.min[a]
    };
    touches
        && o.min[u] <= b.min[u]
        && o.max[u] >= b.max[u]
        && o.min[v] <= b.min[v]
        && o.max[v] >= b.max[v]
}

/// 输出格 `pos`（区块内坐标 `local`）里 `id` 的全部可见面。
pub fn mesh_boxes(s: &Sampler, pos: BlockPos, local: [i32; 3], id: BlockId, out: &mut ChunkMesh) {
    let Some(def) = s.registry.def(id) else {
        return;
    };
    let parts: Vec<PartBox> = match &def.shape {
        Shape::Boxes(b) => b
            .iter()
            .map(|&aabb| PartBox {
                aabb,
                textures: def.textures,
                tilt: Tilt::NONE,
            })
            .collect(),
        Shape::Parts(_) => parts_boxes(s.world, s.registry, pos),
        Shape::Full => return,
    };
    let mesh = if def.translucent {
        &mut out.translucent
    } else {
        &mut out.opaque
    };
    let mut flags = 0;
    if def.waving {
        flags |= FLAG_WAVING;
    }
    // A model that merely gives off light (a machine's glow) stays lit by the
    // world: at night it is as dark as its surroundings. Only bright light
    // sources look self-lit. Marking single faces such as screens needs a
    // per-face flag in the pack format, which does not exist yet.
    let glows = match def.shape {
        Shape::Parts(_) => def.emission >= SELF_LIT_MIN,
        _ => def.emission > 0,
    };
    if glows {
        flags |= FLAG_EMISSIVE;
    }
    for (bi, pb) in parts.iter().enumerate() {
        let b = &pb.aabb;
        if !pb.tilt.is_none() {
            mesh_tilted(s, pos, local, pb, flags, mesh);
            continue;
        }
        for (fi, &face) in Face::ALL.iter().enumerate() {
            let (n, u, v) = face.axes();
            let axis = |d: [i32; 3]| (0..3).find(|&k| d[k] != 0).unwrap();
            let (a, ua, va) = (axis(n), axis(u), axis(v));
            let positive = n[a] > 0;
            let plane = if positive { b.max[a] } else { b.min[a] };
            let boundary = if positive { plane == UNITS } else { plane == 0 };
            if boundary {
                let nb = s.block(pos.neighbor(face));
                if s.registry.face_occludes(nb, face.opposite()) || (def.translucent && nb == id) {
                    continue;
                }
            }
            let covered = parts
                .iter()
                .enumerate()
                .any(|(oi, o)| oi != bi && hidden_by(b, &o.aabb, a, ua, va, positive));
            if covered {
                continue;
            }
            let light = s
                .world
                .light(if boundary { pos.neighbor(face) } else { pos });
            let (sky, block) = (
                (light.sky as u32 * 17) as u8,
                (light.block as u32 * 17) as u8,
            );
            let base = mesh.vertices.len() as u32;
            for (du, dv) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
                let mut c = [0u8; 3];
                c[a] = plane;
                c[ua] = if du == 0 { b.min[ua] } else { b.max[ua] };
                c[va] = if dv == 0 { b.min[va] } else { b.max[va] };
                mesh.vertices.push(Vertex {
                    pos: [0, 1, 2].map(|k| local[k] as f32 + c[k] as f32 / UNITS as f32),
                    uv: [c[ua] as f32 / UNITS as f32, c[va] as f32 / UNITS as f32],
                    face: fi as u8,
                    texture: pb.textures[fi],
                    ao: 0,
                    sky_light: sky,
                    block_light: block,
                    tint: s.tint.at(if boundary { pos.neighbor(face) } else { pos }),
                    flags,
                });
            }
            mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
        }
    }
}

/// 倾斜的盒子：六个面都输出（不做邻居遮挡），顶点按倾斜转过，贴图仍按转之前的位置取。
/// 法线编号用转之前的面，光照取方块自己所在格。
fn mesh_tilted(
    s: &Sampler,
    pos: BlockPos,
    local: [i32; 3],
    pb: &PartBox,
    flags: u8,
    mesh: &mut crate::mesh::MeshData,
) {
    let b = &pb.aabb;
    let light = s.world.light(pos);
    let (sky, block) = (
        (light.sky as u32 * 17) as u8,
        (light.block as u32 * 17) as u8,
    );
    for (fi, &face) in Face::ALL.iter().enumerate() {
        let (n, u, v) = face.axes();
        let axis = |d: [i32; 3]| (0..3).find(|&k| d[k] != 0).unwrap();
        let (a, ua, va) = (axis(n), axis(u), axis(v));
        let plane = if n[a] > 0 { b.max[a] } else { b.min[a] };
        let base = mesh.vertices.len() as u32;
        for (du, dv) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
            let mut c = [0u8; 3];
            c[a] = plane;
            c[ua] = if du == 0 { b.min[ua] } else { b.max[ua] };
            c[va] = if dv == 0 { b.min[va] } else { b.max[va] };
            let p = pb.tilt.apply(c.map(f32::from));
            mesh.vertices.push(Vertex {
                pos: [0, 1, 2].map(|k| local[k] as f32 + p[k] / UNITS as f32),
                uv: [c[ua] as f32 / UNITS as f32, c[va] as f32 / UNITS as f32],
                face: fi as u8,
                texture: pb.textures[fi],
                ao: 0,
                sky_light: sky,
                block_light: block,
                tint: s.tint.at(pos),
                flags,
            });
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }
}
