//! 把一个平地区块的面弯到环上，再按空间里的位置分到各个区块。
use glam::{DVec3, Vec3};
use mw_ring::{Flat, RingShape, SKIN_LAYERS};
use mw_scene::voxel::vertex::{turned_direction, turned_normal, RING_FIRST, TURNED_FIRST};
use mw_scene::voxel::{ChunkMesh, ChunkVertex, MeshPart, CHUNK};
use std::collections::BTreeMap;

/// 一个空间区块里的两组面，不透明和半透明。
pub(crate) type Faces = [MeshPart; 2];

/// 硬壳顶面在最低一层区块里的高度。
const HULL_TOP: f32 = (CHUNK - SKIN_LAYERS) as f32;

/// 弯好的面，按空间里的区块分开。
pub(crate) fn bend(shape: &RingShape, flat: &ChunkMesh) -> BTreeMap<[i32; 3], Faces> {
    let mut out: BTreeMap<[i32; 3], Faces> = BTreeMap::new();
    let origin = Vec3::from(flat.origin()).as_dvec3();
    for (which, part) in [&flat.opaque, &flat.translucent].into_iter().enumerate() {
        // 正反两面都画的面片会连着出现两次，用同样四个顶点；渲染器认这个，要照样留着。
        let mut last = None;
        for quad in part.indices.chunks_exact(6) {
            let first = quad.iter().copied().min().unwrap_or(0);
            let corners = &part.vertices[first as usize..first as usize + 4];
            // 硬壳的底面在环的内部，看不到。
            if flat.key[1] < 0 && corners.iter().all(|v| v.pos[1] < HULL_TOP - 0.5) {
                continue;
            }
            let at = [0, 1, 2, 3].map(|i| place(shape, origin, &corners[i]));
            let middle = at.iter().sum::<DVec3>() / 4.;
            let key = (middle / f64::from(CHUNK)).floor().as_ivec3();
            let faces = &mut out.entry(key.to_array()).or_default()[which];
            if last != Some(first) {
                let corner = (key * CHUNK).as_dvec3();
                let bent = corners.iter().zip(at).map(|(v, at)| ChunkVertex {
                    pos: (at - corner).as_vec3().to_array(),
                    normal: normal(shape, origin, v),
                    ..*v
                });
                faces.vertices.extend(bent);
                last = Some(first);
            }
            let base = faces.vertices.len() as u32 - 4;
            faces.indices.extend(quad.iter().map(|i| base + i - first));
        }
    }
    out
}

/// 弯之前把大面切成多长，沿环、绕截面，格。截面的圆角半径只有 6 格，要切得细一些。
const PIECE: [f32; 3] = [8., 16., 4.];

/// 把合并出来的大矩形切小。只认四角依次相连的矩形。
pub(crate) fn split(part: &MeshPart) -> MeshPart {
    let mut out = MeshPart::default();
    for quad in part.indices.chunks_exact(6) {
        let first = quad.iter().copied().min().unwrap_or(0);
        let c = &part.vertices[first as usize..first as usize + 4];
        let p = [0, 1, 2, 3].map(|i| Vec3::from(c[i].pos));
        let pieces = |edge: Vec3| {
            let n = (edge.abs() / Vec3::from(PIECE)).max_element();
            (n.ceil() as u32).max(1)
        };
        let (across, down) = (pieces(p[1] - p[0]), pieces(p[3] - p[0]));
        for i in 0..across * down {
            let base = out.vertices.len() as u32;
            for corner in [[0, 0], [1, 0], [1, 1], [0, 1]] {
                let a = (i % across + corner[0]) as f32 / across as f32;
                let b = (i / across + corner[1]) as f32 / down as f32;
                let mix = |v: [f32; 4]| {
                    (v[0] * (1. - a) + v[1] * a) * (1. - b) + (v[3] * (1. - a) + v[2] * a) * b
                };
                out.vertices.push(ChunkVertex {
                    pos: std::array::from_fn(|k| mix([0, 1, 2, 3].map(|j| p[j][k]))),
                    u: mix([0, 1, 2, 3].map(|j| f32::from(c[j].u))) as u8,
                    v: mix([0, 1, 2, 3].map(|j| f32::from(c[j].v))) as u8,
                    ..c[0]
                });
            }
            out.indices.extend(quad.iter().map(|k| base + k - first));
        }
    }
    out
}

fn place(shape: &RingShape, origin: DVec3, v: &ChunkVertex) -> DVec3 {
    let p = origin + Vec3::from(v.pos).as_dvec3();
    DVec3::from_array(shape.to_world(Flat {
        u: p.x,
        h: p.y,
        s: p.z,
    }))
}

/// 贴着格子三个轴的面写环面专用的编号；本来就斜的面直接转过去，取最近的一格方向。
fn normal(shape: &RingShape, origin: DVec3, v: &ChunkVertex) -> u8 {
    if v.normal < TURNED_FIRST {
        return RING_FIRST + v.normal;
    }
    let n = turned_direction(v.normal);
    let at = origin + Vec3::from(v.pos).as_dvec3();
    let f = shape.frame(at.x, at.z);
    let [x, y, z] = [f.along, f.up, f.around].map(|a| DVec3::from_array(a).as_vec3());
    turned_normal(x * n.x + y * n.y + z * n.z)
}
