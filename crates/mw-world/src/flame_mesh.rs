//! 火苗面片：盒子模型里标了 `flame` 的盒子不画盒面，改成沿两条对角线立着的两片。
//! 盒子只给出火苗占多大；叠在另一团上面的尖端盒子并进下面那团。
//! 面片始终竖直，挂墙火把的杆斜着，火苗也朝上。

use crate::coords::BlockPos;
use crate::face::Sampler;
use crate::mesh::{MeshData, Vertex, FLAG_FLAME};
use crate::parts::PartBox;
use crate::shape_mesh::cell_light;
use crate::state::UNITS;

/// 一团最多几个序号：`uv` 在顶点格式里是 1/32 步长的一个字节。
const PHASES: usize = 7;
/// 面片的边长相对盒子放大多少：着色器画出的火苗比面片窄。
const WIDEN: f32 = 1.5;
/// 面片高度相对盒子放大多少：火舌往上窜的余量。
const RISE: f32 = 1.35;

/// 两片的方向，从一端到另一端。
const PLANES: [[[f32; 2]; 2]; 2] = [[[-1.0, -1.0], [1.0, 1.0]], [[-1.0, 1.0], [1.0, -1.0]]];

/// `top` 是不是叠在 `base` 上的尖端。
fn rides(top: &PartBox, base: &PartBox) -> bool {
    let (t, b) = (&top.aabb, &base.aabb);
    t.min[1] == b.max[1]
        && [0, 2]
            .iter()
            .all(|&a| t.min[a] >= b.min[a] && t.max[a] <= b.max[a])
}

/// 输出 `parts` 里全部火苗。
pub(crate) fn mesh_flames(
    s: &Sampler,
    pos: BlockPos,
    local: [i32; 3],
    parts: &[PartBox],
    mesh: &mut MeshData,
) {
    let flames = || parts.iter().filter(|p| p.flame);
    let roots = flames().filter(|p| !flames().any(|o| rides(p, o)));
    for (n, root) in roots.enumerate() {
        let b = root.aabb;
        let top = flames()
            .filter(|o| rides(o, root))
            .map(|o| o.aabb.max[1])
            .fold(b.max[1], u8::max);
        let (x, z) = (
            f32::from(b.min[0] + b.max[0]) / 2.0,
            f32::from(b.min[2] + b.max[2]) / 2.0,
        );
        // 根部中心跟着盒子一起倾斜，之后向上直立。
        let foot = root.tilt.apply([x, f32::from(b.min[1]), z]);
        let half = f32::from((b.max[0] - b.min[0]).max(b.max[2] - b.min[2])) / 2.0 * WIDEN;
        let height = f32::from(top - b.min[1]) * RISE;
        let light = cell_light(s, pos, s.block(pos));
        let tint = s.tint.at(pos);
        let phase = (n % PHASES) as f32;
        for [from, to] in PLANES {
            let base = mesh.vertices.len() as u32;
            for (end, up, u) in [
                (from, 0.0, 0.0),
                (to, 0.0, 1.0),
                (to, 1.0, 1.0),
                (from, 1.0, 0.0),
            ] {
                let p = [
                    foot[0] + end[0] * half,
                    foot[1] + up * height,
                    foot[2] + end[1] * half,
                ];
                mesh.vertices.push(Vertex {
                    pos: [0, 1, 2].map(|k| local[k] as f32 + p[k] / UNITS as f32),
                    uv: [phase + u, up],
                    face: 4,
                    texture: root.textures[4],
                    ao: 0,
                    sky_light: light.sky * 17,
                    block_light: light.block * 17,
                    tint,
                    flags: FLAG_FLAME,
                });
            }
            // 正反两种绕向各一遍，背面剔除下两面都看得见。
            let both = [0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2];
            mesh.indices.extend(both.map(|i| base + i));
        }
    }
}
