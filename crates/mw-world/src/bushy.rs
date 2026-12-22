//! 蓬松树叶：给露在外面的树叶方块加两张交叉的叶簇，伸出方块边缘，让树冠轮廓变圆。
//!
//! 叶簇只有贴图和四边形，不改碰撞、点选与光照。朝向、倾斜和偏移由方块坐标决定，
//! 同一棵树每次重建网格都一样。只输出朝着露出方向的那一面，被包住的树叶不加。

use crate::block::BlockId;
use crate::coords::{BlockPos, ChunkPos, Face, CHUNK_SIZE};
use crate::face::Sampler;
use crate::finish::BlockFinish;
use crate::mesh::{MeshData, Vertex, FLAG_CARD};
use crate::petals::blossom;

/// 叶簇半边长（方块）。贴图画 2×2 格，四周留 3 像素不用。
const HALF: f32 = 13. / 16.;
/// 叶簇向露出方向推出的距离。
const PUSH: f32 = 0.14;
/// 叶簇上端向一侧倾斜的角度（弧度），从上往下看时也有面积。
const LEAN: f32 = 0.42;
/// 朝向随机偏转的最大角度（弧度）。
const TURN: f32 = 0.3;
/// 叶簇的面与露出方向夹角余弦大于它才输出。
const FACING: f32 = 0.3;

/// 坐标散列，只用整数运算，各平台一致。
pub(crate) fn hash(p: BlockPos) -> u32 {
    let mut h = (p.x as u32).wrapping_mul(0x9E37_79B1)
        ^ (p.y as u32).wrapping_mul(0x85EB_CA77)
        ^ (p.z as u32).wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 13)
}

/// 取散列的 8 位，换成 -1..=1。
pub(crate) fn signed(h: u32, shift: u32) -> f32 {
    ((h >> shift) & 255) as f32 / 127.5 - 1.
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// 树叶方块 `pos` 露在外面的方向。
fn open_faces<'a>(s: &'a Sampler<'a>, pos: BlockPos) -> impl Iterator<Item = Face> + 'a {
    Face::ALL.into_iter().filter(move |&f| {
        let n = s.block(pos.neighbor(f));
        !s.registry.face_occludes(n, f.opposite()) && !s.is_bushy(n)
    })
}

/// 把 `chunk` 里全部叶簇和花瓣加到 `mesh`。
pub(crate) fn mesh_bushy(s: &Sampler, chunk: ChunkPos, mesh: &mut MeshData) {
    let origin = chunk.origin();
    let (mut last, mut finish) = (BlockId(0), BlockFinish::default());
    for y in 0..CHUNK_SIZE {
        for z in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let pos = origin.offset([x, y, z]);
                let id = s.block(pos);
                if id != last {
                    finish = s
                        .registry
                        .def(id)
                        .map_or(BlockFinish::default(), |d| d.finish);
                    last = id;
                }
                if let Some(texture) = finish.bushy {
                    clump(s, pos, [x, y, z], texture, mesh);
                }
                if let Some(petals) = finish.petals {
                    blossom(s, pos, [x, y, z], petals, mesh);
                }
            }
        }
    }
}

/// 叶簇这一面按哪个方块面受光；不朝任何露出方向时返回 `None`（不输出）。
///
/// 有露出的侧面就跟最接近的侧面走，和背后的树叶方块明暗一致；只露顶面或底面时才按顶底受光。
fn lit_as(n: [f32; 3], open: &[[f32; 3]]) -> Option<u8> {
    if !open.iter().any(|&o| dot(n, o) > FACING) {
        return None;
    }
    let index = |o: &[f32; 3]| {
        Face::ALL
            .into_iter()
            .position(|f| f.axes().0.map(|v| v as f32) == *o)
    };
    let sides = open.iter().filter(|o| o[1] == 0. && dot(n, **o) > 0.);
    sides
        .max_by(|a, b| dot(n, **a).total_cmp(&dot(n, **b)))
        .or_else(|| open.iter().find(|o| o[1] != 0.))
        .and_then(index)
        .map(|i| i as u8)
}

fn clump(s: &Sampler, pos: BlockPos, local: [i32; 3], texture: u32, mesh: &mut MeshData) {
    let mut open = [[0f32; 3]; 6];
    let mut count = 0;
    let mut light = s.light(pos);
    let mut push = [0f32; 3];
    for f in open_faces(s, pos) {
        let n = f.axes().0;
        open[count] = n.map(|v| v as f32);
        count += 1;
        let l = s.light(pos.neighbor(f));
        light.sky = light.sky.max(l.sky);
        light.block = light.block.max(l.block);
        for (p, v) in push.iter_mut().zip(n) {
            *p += v as f32;
        }
    }
    if count == 0 {
        return;
    }
    let open = &open[..count];
    let h = hash(pos);
    let len = dot(push, push).sqrt().max(1.);
    let centre: [f32; 3] = std::array::from_fn(|k| local[k] as f32 + 0.5 + push[k] / len * PUSH);
    let tint = s.tint.at(pos);
    for k in 0..2u32 {
        let yaw = std::f32::consts::FRAC_PI_4
            + k as f32 * std::f32::consts::FRAC_PI_2
            + signed(h, 8 * k) * TURN;
        let (sin, cos) = yaw.sin_cos();
        let lean = if (h >> (16 + k)) & 1 == 0 {
            LEAN
        } else {
            -LEAN
        };
        let (ls, lc) = lean.sin_cos();
        let up = [-sin * ls, lc, cos * ls];
        let normal = [-sin * lc, -ls, cos * lc];
        let mirror = (h >> (18 + k)) & 1 == 1;
        for sign in [1f32, -1.] {
            let n = normal.map(|v| v * sign);
            let Some(face) = lit_as(n, open) else {
                continue;
            };
            let right = cross(up, n);
            let base = mesh.vertices.len() as u32;
            for (i, j) in [(-1f32, -1f32), (1., -1.), (1., 1.), (-1., 1.)] {
                let u = if mirror { -i } else { i };
                mesh.vertices.push(Vertex {
                    pos: std::array::from_fn(|a| centre[a] + (right[a] * i + up[a] * j) * HALF),
                    // 贴图坐标以整张贴图为 1，贴图是 2 格宽。
                    uv: [0.5 + u * HALF / 2., 0.5 - j * HALF / 2.],
                    face,
                    texture,
                    ao: u8::from(j < 0.),
                    sky_light: light.sky * 17,
                    block_light: light.block * 17,
                    tint,
                    flags: FLAG_CARD,
                });
            }
            mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
        }
    }
}
