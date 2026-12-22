//! 手里的火苗：标了 `flame` 的盒子不画盒面，改成立着的两片面片。
//! 面片朝世界的上方，握着的杆怎么转都一样；手一动，火尖往反方向偏。

use super::{Quad, CUBE_SIZE};
use crate::voxel::parts_spec::BoxSpec;
use glam::{Mat4, Vec3};

/// 面片相对盒子放大多少，与世界里的火苗一致。
const WIDEN: f32 = 1.5;
const RISE: f32 = 1.35;
/// 握点每秒动一格时火尖偏多少。
const DRAG: f32 = 0.07;
/// 偏得最多是面片高度的几倍。
const MOST: f32 = 0.9;

/// 一团火，手坐标系。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flame {
    pub foot: [f32; 3],
    pub half: f32,
    pub height: f32,
    /// 提供底色的贴图，编号含义同 [`Quad::image`]。
    pub image: u16,
}

/// 叠在 `base` 上的尖端。
fn rides(top: &BoxSpec, base: &BoxSpec) -> bool {
    top.from[1] == base.to[1]
        && [0, 2]
            .iter()
            .all(|&a| top.from[a] >= base.from[a] && top.to[a] <= base.to[a])
}

/// `boxes` 里的火苗，坐标和 [`super::boxes`] 一致。尖端盒子并进下面那团。
pub fn flames(boxes: &[BoxSpec], image: &dyn Fn(&BoxSpec) -> u16) -> Vec<Flame> {
    let lowest = boxes
        .iter()
        .map(|b| b.from[1].min(b.to[1]))
        .min()
        .unwrap_or(0);
    let lit = || boxes.iter().filter(|b| b.flame);
    let scale = CUBE_SIZE / 32.;
    lit()
        .filter(|b| !lit().any(|o| rides(b, o)))
        .map(|b| {
            let top = lit()
                .filter(|o| rides(o, b))
                .map(|o| o.to[1])
                .fold(b.to[1], u8::max);
            let mid = |a: usize| (f32::from(b.from[a]) + f32::from(b.to[a])) / 2. - 16.;
            let wide = (b.to[0] - b.from[0]).max(b.to[2] - b.from[2]);
            Flame {
                foot: [mid(0), f32::from(b.from[1] - lowest), mid(2)].map(|v| v * scale),
                half: f32::from(wide) / 2. * WIDEN * scale,
                height: f32::from(top - b.from[1]) * RISE * scale,
                image: image(b),
            }
        })
        .collect()
}

impl Flame {
    /// 按 `place` 摆到视图空间后的两片，正反两面都给出。`up` 是世界的上方在视图里的方向，
    /// `bend` 是火尖的偏移，`order` 错开同一样东西上几团火的节拍。
    pub fn cards(&self, place: Mat4, up: Vec3, bend: Vec3, order: usize) -> Vec<Quad> {
        let scale = place.transform_vector3(Vec3::Y).length();
        let foot = place.transform_point3(Vec3::from(self.foot));
        let (half, height) = (self.half * scale, self.height * scale);
        let side = up.cross(-foot).normalize_or(Vec3::X);
        let deep = side.cross(up).normalize_or(Vec3::Z);
        let tip = up * height + bend.clamp_length_max(height * MOST);
        let phase = (order % 7) as f32;
        let mut out = Vec::with_capacity(4);
        for across in [side + deep, side - deep] {
            let edge = across.normalize_or(Vec3::X) * half * std::f32::consts::SQRT_2;
            let pos = [
                foot - edge,
                foot + edge,
                foot + edge + tip,
                foot - edge + tip,
            ];
            let quad = Quad {
                pos: pos.map(|v| v.to_array()),
                uv: [[0., 0.], [0.999, 0.], [0.999, 1.], [0., 1.]].map(|[u, v]| [phase + u, v]),
                normal: up.to_array(),
                image: self.image,
            };
            let mut back = quad;
            back.pos.reverse();
            back.uv.reverse();
            out.extend([quad, back]);
        }
        out
    }
}

/// 火尖跟着手的动作偏：记住上一帧握火的位置。
#[derive(Clone, Copy, Debug, Default)]
pub struct Sway {
    last: Option<Vec3>,
    bend: Vec3,
}

impl Sway {
    /// `foot` 是火根在视图里的位置，返回这一帧火尖的偏移。
    pub fn step(&mut self, foot: Vec3, up: Vec3, dt: f32) -> Vec3 {
        let dt = dt.clamp(0., 0.1);
        let last = self.last.replace(foot).unwrap_or(foot);
        if dt > 0. {
            let speed = (foot - last) / dt;
            // 只要横向的分量，上下动不把火压扁。
            let across = speed - up * speed.dot(up);
            self.bend = self.bend.lerp(-across * DRAG, 1. - (-12. * dt).exp());
        }
        self.bend
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(from: [u8; 3], to: [u8; 3], flame: bool) -> BoxSpec {
        BoxSpec {
            from,
            to,
            faces: Default::default(),
            tilt: None,
            glow: false,
            flame,
        }
    }

    #[test]
    fn a_tip_box_joins_the_flame_below_and_the_stick_is_not_a_flame() {
        let boxes = [
            part([14, 0, 14], [18, 20, 18], false),
            part([12, 20, 12], [20, 26, 20], true),
            part([14, 26, 14], [18, 30, 18], true),
        ];
        let found = flames(&boxes, &|_| 3);
        assert_eq!(found.len(), 1);
        let f = found[0];
        assert_eq!(f.image, 3);
        assert!((f.foot[1] - 20. / 32. * CUBE_SIZE).abs() < 1e-6);
        assert!((f.height - 10. / 32. * CUBE_SIZE * RISE).abs() < 1e-6);
    }

    #[test]
    fn cards_stay_upright_however_the_hand_is_turned() {
        let f = Flame {
            foot: [0., 0.1, 0.],
            half: 0.05,
            height: 0.2,
            image: 0,
        };
        let place = Mat4::from_translation(Vec3::new(0.3, -0.3, -0.6)) * Mat4::from_rotation_z(1.2);
        let cards = f.cards(place, Vec3::Y, Vec3::ZERO, 0);
        assert_eq!(cards.len(), 4);
        for q in cards {
            let ys = q.pos.map(|p| p[1]);
            let (low, high) = ys
                .iter()
                .fold((f32::MAX, f32::MIN), |(a, b), &y| (a.min(y), b.max(y)));
            assert!((high - low - 0.2).abs() < 1e-5);
        }
    }

    #[test]
    fn the_tip_trails_a_moving_hand_and_settles_when_it_stops() {
        let mut sway = Sway::default();
        sway.step(Vec3::ZERO, Vec3::Y, 0.016);
        let moving = sway.step(Vec3::new(0.02, 0., 0.), Vec3::Y, 0.016);
        assert!(moving.x < 0.);
        let mut rest = moving;
        for _ in 0..100 {
            rest = sway.step(Vec3::new(0.02, 0., 0.), Vec3::Y, 0.016);
        }
        assert!(rest.length() < 1e-4);
    }
}
