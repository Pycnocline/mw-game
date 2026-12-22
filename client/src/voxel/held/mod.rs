//! 手里东西的模型：纯网格数据，第一人称和第三人称共用。
//!
//! 手坐标系：原点在握点，+Y 向上，+Z 朝前（离开拿东西的人），+X 向右手法则的左侧，单位为格。
//! 每个面带一个 `image` 编号，指向调用方自己的贴图清单；贴图坐标是 0..1。
//! 本模块不认识材质包、纹理数组和显卡。
//!
//! - [`cube`]：整格方块，六张贴图按 [`NORMALS`] 顺序；
//! - [`boxes`]：带自己形状的方块（机器、火把等）；
//! - [`slab`]：把图标按像素挤出厚度的工具和物品；
//! - [`arm`]：手臂和手套。
//! - [`flames`]：火把之类手里会动的火苗。
mod arm;
mod flame;
mod motion;
mod slab;

pub use arm::{arm, ARM_IMAGES};
pub use flame::{flames, Flame, Sway};
pub use motion::{HandMotion, Input, Pose};
pub use slab::{slab, Grip, SLAB_SIZE};

use crate::voxel::parts_spec::BoxSpec;
use crate::voxel::vertex::NORMALS;

/// 一个四边形，角点从外面看逆时针。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub pos: [[f32; 3]; 4],
    pub uv: [[f32; 2]; 4],
    pub normal: [f32; 3],
    pub image: u16,
}

/// 手里拿的整格方块的边长。
pub const CUBE_SIZE: f32 = 0.26;

/// 盒子一个面的取法：法线、贴图向右、贴图向上。`right × up = normal`。
pub(crate) const FACES: [([f32; 3], [f32; 3], [f32; 3]); 6] = crate::voxel::drops::FACES;

/// 轴对齐盒子的六个面。`images`、`uvs` 按 [`NORMALS`] 顺序，`uvs` 是 `[左, 上, 右, 下]`。
pub(crate) fn push_box(
    out: &mut Vec<Quad>,
    min: [f32; 3],
    max: [f32; 3],
    images: [u16; 6],
    uvs: [[f32; 4]; 6],
) {
    const CORNERS: [(f32, f32); 4] = [(0., 0.), (1., 0.), (1., 1.), (0., 1.)];
    for (face, (n, r, u)) in FACES.iter().enumerate() {
        let [left, top, right, bottom] = uvs[face];
        let pos = CORNERS.map(|(a, b)| {
            std::array::from_fn(|i| {
                let low = |axis: f32, t: f32| match axis {
                    v if v > 0. => t,
                    _ => 1. - t,
                };
                let k = if n[i] != 0. {
                    f32::from(u8::from(n[i] > 0.))
                } else if r[i] != 0. {
                    low(r[i], a)
                } else {
                    low(u[i], b)
                };
                min[i] + (max[i] - min[i]) * k
            })
        });
        out.push(Quad {
            pos,
            uv: CORNERS.map(|(a, b)| [left + (right - left) * a, bottom + (top - bottom) * b]),
            normal: *n,
            image: images[face],
        });
    }
}

/// 整格方块，中心在握点上方半个边长处。`image` 编号 0..6 就是面的顺序。
pub fn cube() -> Vec<Quad> {
    let h = CUBE_SIZE / 2.;
    let mut out = Vec::with_capacity(6);
    let images = std::array::from_fn(|face| face as u16);
    push_box(
        &mut out,
        [-h, 0., -h],
        [h, 2. * h, h],
        images,
        [[0., 0., 1., 1.]; 6],
    );
    debug_assert_eq!(out.len(), NORMALS.len());
    out
}

/// 带自己形状的方块：`boxes` 是资源包里的盒子（1/32 格），整格缩到 [`CUBE_SIZE`]。
/// `image` 给出盒子某个面用哪张贴图。形状水平居中，最低处落在握点上。
pub fn boxes(boxes: &[BoxSpec], image: &dyn Fn(&BoxSpec, usize) -> u16) -> Vec<Quad> {
    const UNITS: f32 = 32.;
    let lowest = boxes
        .iter()
        .map(|b| b.from[1].min(b.to[1]))
        .min()
        .unwrap_or(0);
    let mut out = Vec::with_capacity(boxes.len() * 6);
    for b in boxes.iter().filter(|b| !b.flame) {
        let at = |p: [u8; 3]| {
            let shifted = [
                f32::from(p[0]) - UNITS / 2.,
                f32::from(p[1]) - f32::from(lowest),
                f32::from(p[2]) - UNITS / 2.,
            ];
            shifted.map(|v| v / UNITS * CUBE_SIZE)
        };
        let images = std::array::from_fn(|face| image(b, face));
        // 贴图按盒子在整格里的位置取，和放下去的样子一致。
        let frac = |v: u8| f32::from(v) / UNITS;
        let uvs = std::array::from_fn(|face| {
            let (_, r, u) = FACES[face];
            let span = |axis: [f32; 3]| {
                let i = axis.iter().position(|v| *v != 0.).unwrap_or(0);
                let (a, z) = (frac(b.from[i]), frac(b.to[i]));
                if axis[i] > 0. {
                    [a, z]
                } else {
                    [1. - z, 1. - a]
                }
            };
            let ([left, right], [low, high]) = (span(r), span(u));
            [left, 1. - high, right, 1. - low]
        });
        push_box(&mut out, at(b.from), at(b.to), images, uvs);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    fn faces_out(quads: &[Quad]) {
        for q in quads {
            let p = q.pos.map(Vec3::from);
            let n = (p[1] - p[0]).cross(p[2] - p[0]);
            assert!(n.dot(Vec3::from(q.normal)) > 0., "{q:?}");
        }
    }

    #[test]
    fn a_cube_has_six_outward_faces_each_with_its_own_image() {
        let quads = cube();
        faces_out(&quads);
        assert_eq!(
            quads.iter().map(|q| q.image).collect::<Vec<_>>(),
            [0, 1, 2, 3, 4, 5]
        );
    }

    #[test]
    fn pack_boxes_shrink_to_the_hand_and_rest_on_the_grip() {
        let stick = BoxSpec {
            from: [14, 8, 14],
            to: [18, 28, 18],
            faces: Default::default(),
            tilt: None,
            glow: false,
            flame: false,
        };
        let quads = boxes(&[stick], &|_, face| face as u16);
        faces_out(&quads);
        let ys: Vec<f32> = quads.iter().flat_map(|q| q.pos.map(|p| p[1])).collect();
        let (low, high) = ys
            .iter()
            .fold((f32::MAX, f32::MIN), |(a, b), &y| (a.min(y), b.max(y)));
        assert_eq!(low, 0.);
        assert!((high - 20. / 32. * CUBE_SIZE).abs() < 1e-6);
    }
}
