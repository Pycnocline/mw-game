//! 把动作套到关节上：每根骨头从站直到这一帧的变换。

use super::{Species, UNIT};
use crate::voxel::actor_anim::ActorAnim;
use glam::{Affine3A, Quat, Vec3};

#[derive(Clone, Copy)]
pub(super) enum Bone {
    Body,
    Head,
    Tail,
    LegFL,
    LegFR,
    LegBL,
    LegBR,
    WingL,
    WingR,
    /// 绕身子转的浮件。
    Orbit,
}

const BONES: usize = 10;

/// 关节位置，模型单位。
struct Joints {
    neck: [f32; 2],
    tail: [f32; 2],
    hip: f32,
    /// 前后腿的胯在哪。
    front: f32,
    back: f32,
    /// 趴下时整个身子降多少。
    lie: f32,
}

fn joints(species: Species) -> Joints {
    let (neck, tail, hip, front, back, lie) = match species {
        Species::Hound => ([27., -12.], [26., 12.], 18., -10., 10.5, 11.),
        Species::Dairy | Species::Mount => ([39., -22.], [41., 22.], 23., -17., 15., 17.),
        Species::Fowl => ([17., -6.], [15., 7.], 8., 0., 0., 6.),
        Species::Fleece => ([28., -16.], [25., 16.], 16., -9.75, 9.25, 11.5),
        Species::Shocker => ([34., -2.], [19., 10.], 15., -7., 7., 11.),
        Species::Blinker => ([47., 0.], [30., 3.], 26., 0., 0., 22.),
    };
    Joints {
        neck,
        tail,
        hip,
        front,
        back,
        lie,
    }
}

/// 绕 `joint`（模型单位）转 `q`。
fn about(x: f32, y: f32, z: f32, q: Quat) -> Affine3A {
    let joint = Vec3::new(x, y, z) * UNIT;
    Affine3A::from_translation(joint) * Affine3A::from_quat(q) * Affine3A::from_translation(-joint)
}

pub(super) fn skeleton(species: Species, anim: &ActorAnim, down: bool) -> [Affine3A; BONES] {
    let j = joints(species);
    let rx = Quat::from_rotation_x;
    let (t, swing) = (anim.clock, if down { 0. } else { anim.leg });
    let body = if down {
        Affine3A::from_translation(Vec3::Y * -j.lie * UNIT)
    } else {
        Affine3A::IDENTITY
    };
    let mut bones = [body; BONES];
    let (look, nod) = if down {
        (0., -0.35)
    } else {
        (anim.head_yaw, -anim.head_pitch)
    };
    bones[Bone::Head as usize] = body
        * about(
            0.,
            j.neck[0],
            j.neck[1],
            Quat::from_rotation_y(look) * rx(nod),
        );
    // 走动和站着时尾巴都左右摇，走起来摇得快。
    let wag = if down {
        0.
    } else {
        (t * if swing.abs() > 0.05 { 9. } else { 4. }).sin() * 0.4
    };
    bones[Bone::Tail as usize] = body
        * about(
            0.,
            j.tail[0],
            j.tail[1],
            Quat::from_rotation_y(wag) * rx(-0.2),
        );
    // 对角的两条腿同相；趴下时前腿前伸、后腿后收。
    let legs = [
        (Bone::LegFL, j.front, swing, 1.5),
        (Bone::LegFR, j.front, -swing, 1.5),
        (Bone::LegBL, j.back, -swing, -1.5),
        (Bone::LegBR, j.back, swing, -1.5),
    ];
    for (bone, z, angle, folded) in legs {
        let angle = if down { folded } else { angle };
        bones[bone as usize] = body * about(0., j.hip, z, rx(angle));
    }
    // 翅膀与手臂：走动时扇或摆。
    for (bone, side) in [(Bone::WingL, -1.), (Bone::WingR, 1.)] {
        let q = match species {
            Species::Fowl => Quat::from_rotation_z(side * swing.abs() * 1.2),
            _ => rx(side * swing * 0.8 + (t * 1.7).sin() * 0.06 * side),
        };
        let top = if species == Species::Fowl { 16. } else { 44. };
        bones[bone as usize] = body * about(side * 7., top, 0., q);
    }
    bones[Bone::Orbit as usize] = Affine3A::from_translation(Vec3::Y * (t * 2.).sin() * 2. * UNIT)
        * body
        * about(0., 0., 0., Quat::from_rotation_y(t * 1.4));
    bones
}
