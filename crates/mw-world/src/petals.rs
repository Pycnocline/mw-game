//! 立体花瓣：近处给十字花草的花头加两圈斜立的花瓣，外圈平展，内圈收拢。
//!
//! 花瓣只有贴图和四边形，不改点选与光照。花头朝向和大小由方块坐标决定，重建网格不变。

use crate::bushy::{hash, signed};
use crate::coords::BlockPos;
use crate::face::Sampler;
use crate::finish::Petals;
use crate::mesh::{MeshData, Vertex, FLAG_CARD};

/// 花瓣按顶面受光（[`crate::Face::ALL`] 的第 2 个）：花朝天开。
const LOOK_FACE: u8 = 2;
/// 一圈几片。
const COUNT: usize = 4;
/// 每圈的花瓣长、宽（方块）、抬起的角度和起始偏转（弧度），外圈在前。
const RINGS: [[f32; 4]; 2] = [
    [5.6 / 16., 5.6 / 16., 0.42, 0.],
    [4.2 / 16., 4.6 / 16., 1.0, std::f32::consts::FRAC_PI_4],
];
/// 花瓣贴图每边几格。
const SHEET: u8 = 4;

/// 给 `pos` 处的花加一个花头。
pub(crate) fn blossom(
    s: &Sampler,
    pos: BlockPos,
    local: [i32; 3],
    look: Petals,
    mesh: &mut MeshData,
) {
    let h = hash(pos);
    let turn = signed(h, 0) * std::f32::consts::FRAC_PI_4;
    let size = 1. + signed(h, 8) * 0.12;
    let light = s.light(pos);
    let tint = s.tint.at(pos);
    let root = [
        local[0] as f32 + 0.5,
        local[1] as f32 + look.height as f32 / 16.,
        local[2] as f32 + 0.5,
    ];
    let step = 1. / SHEET as f32;
    let cell = [look.cell % SHEET, look.cell / SHEET].map(|c| c as f32 * step);
    for [length, width, lift, start] in RINGS {
        let (rise, reach) = (lift.sin() * length * size, lift.cos() * length * size);
        for k in 0..COUNT {
            let yaw = turn + start + k as f32 * std::f32::consts::TAU / COUNT as f32;
            let (sin, cos) = yaw.sin_cos();
            let base = mesh.vertices.len() as u32;
            for (side, out) in [(-0.5f32, 0f32), (0.5, 0.), (0.5, 1.), (-0.5, 1.)] {
                let (across, along) = (side * width * size, out * reach);
                mesh.vertices.push(Vertex {
                    pos: [
                        root[0] + cos * along - sin * across,
                        root[1] + out * rise,
                        root[2] + sin * along + cos * across,
                    ],
                    // v 多加 1 是记号：最高档的着色器靠它把花瓣和叶簇分开。贴图循环平铺，画出来不变。
                    uv: [
                        cell[0] + (side + 0.5) * step,
                        1. + cell[1] + (1. - out) * step,
                    ],
                    face: LOOK_FACE,
                    texture: look.texture,
                    ao: u8::from(out == 0.),
                    sky_light: light.sky * 17,
                    block_light: light.block * 17,
                    tint,
                    flags: FLAG_CARD,
                });
            }
            // 正反两种绕向各一遍，从下面也看得见花瓣。
            let both = [0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2];
            mesh.indices.extend(both.map(|i| base + i));
        }
    }
}
