//! 盒子拼成的方块（半砖、楼梯）的网格。每个盒子的每个面单独判断：
//! 贴着格边界且被邻居整面遮住的面不输出，被同一方块里别的盒子挡住的面也不输出。

use crate::block::{BlockDef, BlockId};
use crate::coords::{BlockPos, Face};
use crate::face::Sampler;
use crate::flame_mesh::mesh_flames;
use crate::mesh::{ChunkMesh, Vertex, FLAG_EMISSIVE, FLAG_WAVING};
use crate::parts::{connection_mask, parts_boxes, PartBox};
use crate::state::{Aabb, Shape, UNITS};
use crate::tilt::Tilt;
use crate::world::Light;

/// 多盒模型的发光值达到这个等级才整体自发光（火把一类的明亮光源）。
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

/// 多盒方块自己所在格的光照。方块若挡光（不透明的多盒模型），
/// 格内存的光是 0，直接取会让所有内部面和倾斜盒子全黑，所以改取自己和六个邻格里最亮的。
pub(crate) fn cell_light(s: &Sampler, pos: BlockPos, id: BlockId) -> Light {
    let own = s.light(pos);
    if !s.registry.is_opaque(id) && s.registry.light_filter(id) == 0 {
        return own;
    }
    Face::ALL.iter().fold(own, |acc, &f| {
        let l = s.light(pos.neighbor(f));
        Light {
            sky: acc.sky.max(l.sky),
            block: acc.block.max(l.block),
        }
    })
}

/// 只朝一个水平方向接着的板，另一头是断面；哪边都没接的单根四面都是。第 i 位对应 `Face::ALL[i]`，对面的下标是 `i ^ 1`。
fn free_end(links: u8) -> u8 {
    let level = [0, 1, 4, 5].into_iter().filter(|i| links & (1 << i) != 0);
    match level.collect::<Vec<u8>>()[..] {
        [only] => 1 << (only ^ 1),
        [] => 0b11_0011,
        _ => 0,
    }
}

/// 上面或下面那格的同种玻璃板有没有接着盒子 `b` 长过去：两格连的方向不同时，伸出去的那截露在外面。
fn carries_on(s: &Sampler, pos: BlockPos, b: &Aabb, face: Face) -> bool {
    let up = face == Face::PosY;
    parts_boxes(s.world, s.registry, pos.neighbor(face))
        .iter()
        .any(|o| {
            let o = &o.aabb;
            let meets = if up { o.min[1] == 0 } else { o.max[1] == UNITS };
            meets
                && [0, 2]
                    .iter()
                    .all(|&k| o.min[k] <= b.min[k] && o.max[k] >= b.max[k])
        })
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
                glow: false,
                flame: false,
            })
            .collect(),
        Shape::Parts(_) => parts_boxes(s.world, s.registry, pos),
        Shape::Cross(_) => return crate::cross_mesh::mesh_cross(s, pos, local, def, out),
        Shape::Full => return,
    };
    let mesh = if def.translucent {
        &mut out.translucent
    } else {
        &mut out.opaque
    };
    let plain = if def.waving { FLAG_WAVING } else { 0 };
    // A model that merely gives off a dim glow stays lit by the
    // world: at night it is as dark as its surroundings. Only bright light
    // sources look self-lit, and where the model marks its glowing boxes, only those.
    let glows = match def.shape {
        Shape::Parts(_) => def.emission >= SELF_LIT_MIN,
        _ => def.emission > 0,
    };
    // 玻璃板没接上东西的那一头露出断面，用上下边那张贴图封住。
    let ends = match def.finish.joins {
        Some(_) => free_end(connection_mask(s.world, s.registry, pos)),
        None => 0,
    };
    let marked = def.emission > 0 && parts.iter().any(|p| p.glow);
    mesh_flames(s, pos, local, &parts, mesh);
    for (bi, pb) in parts.iter().enumerate() {
        if pb.flame {
            continue;
        }
        let lit = if marked { pb.glow } else { glows };
        let flags = plain | if lit { FLAG_EMISSIVE } else { 0 };
        let b = &pb.aabb;
        if !pb.tilt.is_none() {
            mesh_tilted(s, id, pos, local, pb, flags, mesh);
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
                // 玻璃板顶着整块玻璃时，那一面由整块的画，叠两层会闪。
                let whole = |d: &BlockDef| d.translucent && d.solid && d.shape == Shape::Full;
                let level = !matches!(face, Face::PosY | Face::NegY);
                let same = nb == id && (level || carries_on(s, pos, b, face));
                let glass = def.translucent && (same || s.registry.def(nb).is_some_and(whole));
                if s.registry.face_occludes(nb, face.opposite()) || glass {
                    continue;
                }
            }
            let covered = parts
                .iter()
                .enumerate()
                .any(|(oi, o)| oi != bi && !o.flame && hidden_by(b, &o.aabb, a, ua, va, positive));
            if covered {
                continue;
            }
            let sample_pos = if boundary { pos.neighbor(face) } else { pos };
            let light = if boundary {
                s.light(sample_pos)
            } else {
                cell_light(s, pos, id)
            };
            let tint = s.tint.at(sample_pos);
            let (sky, block) = (
                (light.sky as u32 * 17) as u8,
                (light.block as u32 * 17) as u8,
            );
            let texture = match def.finish.joins {
                Some(_) if ends & (1 << fi) != 0 => pb.textures[2],
                Some(joins) if joins.part == pb.textures[fi] => joins.tile(face, |d| {
                    s.block(pos.offset(d)) == id
                        && match d[1] {
                            1 => carries_on(s, pos, b, Face::PosY),
                            -1 => carries_on(s, pos, b, Face::NegY),
                            _ => true,
                        }
                }),
                _ => pb.textures[fi],
            };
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
                    texture,
                    ao: 0,
                    sky_light: sky,
                    block_light: block,
                    tint,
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
    id: BlockId,
    pos: BlockPos,
    local: [i32; 3],
    pb: &PartBox,
    flags: u8,
    mesh: &mut crate::mesh::MeshData,
) {
    let b = &pb.aabb;
    let light = cell_light(s, pos, id);
    let tint = s.tint.at(pos);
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
                tint,
                flags,
            });
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }
}
