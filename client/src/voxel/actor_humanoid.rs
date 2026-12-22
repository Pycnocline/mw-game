//! Blocky humanoid actors: head, optional peaked cap, torso, two arms and two
//! legs, each a box with its own textures. Pure data and functions like
//! [`crate::voxel::actor_mesh`]: the play layer picks the resident tiles
//! ([`ActorSkin`]) and [`push_humanoid`] adds the boxes to a mesh part.
//! Face order everywhere is [`NORMALS`]: +X, -X, +Y, -Y, +Z (front), -Z.

use crate::voxel::actor_anim::ActorAnim;
use crate::voxel::actors::ActorRenderInstance;
use crate::voxel::drops::{nearest_normal, FACES};
use crate::voxel::mesh::MeshPart;
use crate::voxel::vertex::ChunkVertex;

/// Resident texture slots and pose of one humanoid kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActorSkin {
    /// Head faces.
    pub head: [u16; 6],
    /// Cap tiles `[front, side, top]`; `None` for a bare head.
    pub cap: Option<[u16; 3]>,
    /// Torso faces.
    pub torso: [u16; 6],
    /// One tile for every face of an arm.
    pub arm: u16,
    /// One tile for every face of a leg.
    pub leg: u16,
    /// Arm pitch in radians for `[left, right]`: negative lifts the arm forward.
    pub arm_pitch: [f32; 2],
}

/// Model height in model units; every size below is a fraction of it.
const MODEL_H: f32 = 1.8;

type V3 = [f32; 3];

/// One box of a figure: where it hangs from, its centre relative to that
/// pivot, half extents, pitch around the pivot's X axis, then turn around
/// its Y axis, and its tiles.
struct Part {
    pivot: V3,
    offset: V3,
    half: V3,
    pitch: f32,
    turn: f32,
    tiles: [u16; 6],
}

fn pitch_x(v: V3, a: f32) -> V3 {
    let (s, c) = a.sin_cos();
    [v[0], v[1] * c - v[2] * s, v[1] * s + v[2] * c]
}

fn yaw_y(v: V3, a: f32) -> V3 {
    let (s, c) = a.sin_cos();
    [v[0] * c + v[2] * s, v[1], -v[0] * s + v[2] * c]
}

fn push_part(out: &mut MeshPart, feet: V3, yaw: f32, light: [u8; 2], p: &Part) {
    const UV: [[u8; 2]; 4] = [[0, 1], [1, 1], [1, 0], [0, 0]];
    for (face, (n, r, u)) in FACES.iter().enumerate() {
        let extent = |axis: &V3| {
            axis.iter()
                .zip(p.half)
                .map(|(a, h)| a.abs() * h)
                .sum::<f32>()
        };
        let (depth, er, eu) = (extent(n), extent(r), extent(u));
        let normal = nearest_normal(yaw_y(pitch_x(*n, p.pitch), yaw + p.turn));
        let base = out.vertices.len() as u32;
        for (k, (sr, su)) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
            .into_iter()
            .enumerate()
        {
            let corner: V3 = std::array::from_fn(|i| {
                p.offset[i] + n[i] * depth + r[i] * sr * er + u[i] * su * eu
            });
            let w = yaw_y(pitch_x(corner, p.pitch), yaw + p.turn);
            out.vertices.push(ChunkVertex {
                pos: std::array::from_fn(|i| feet[i] + yaw_y(p.pivot, yaw)[i] + w[i]),
                normal,
                u: UV[k][0],
                v: UV[k][1],
                tile: p.tiles[face],
                block_light: light[0],
                sky_light: light[1],
                ao: 0,
                flags: 0,
            });
        }
        out.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

/// Adds the whole figure of `a` standing at `feet` (chunk-relative), posed by `anim`.
pub fn push_humanoid(
    out: &mut MeshPart,
    feet: V3,
    a: &ActorRenderInstance,
    anim: &ActorAnim,
    skin: &ActorSkin,
    light: [u8; 2],
) {
    let s = a.height / MODEL_H;
    let sc = |v: V3| v.map(|x| x * s);
    let yaw = anim.yaw.unwrap_or(a.yaw);
    let mut add = |pivot: V3, offset: V3, half: V3, [pitch, turn]: [f32; 2], tiles: [u16; 6]| {
        let part = Part {
            pivot: sc(pivot),
            offset: sc(offset),
            half: sc(half),
            pitch,
            turn,
            tiles,
        };
        push_part(out, feet, yaw, light, &part);
    };
    let leg_half = [0.1125, 0.3375, 0.1125];
    for (side, dir) in [(-1.0_f32, 1.0_f32), (1.0, -1.0)] {
        let hip = [side * 0.1125, 0.675, 0.0];
        add(
            hip,
            [0.0, -0.3375, 0.0],
            leg_half,
            [dir * anim.leg, 0.0],
            [skin.leg; 6],
        );
    }
    add(
        [0.0; 3],
        [0.0, 1.0125, 0.0],
        [0.225, 0.3375, 0.1125],
        [0.0; 2],
        skin.torso,
    );
    for (i, side) in [-1.0_f32, 1.0].into_iter().enumerate() {
        let shoulder = [side * 0.3375, 1.35, 0.0];
        add(
            shoulder,
            [0.0, -0.3375, 0.0],
            [0.1125, 0.3375, 0.1125],
            [skin.arm_pitch[i] - side * anim.arm, 0.0],
            [skin.arm; 6],
        );
    }
    // 头和帽子绕脖子一起转。
    let neck = [0.0, 1.35, 0.0];
    let look = [anim.head_pitch, anim.head_yaw];
    add(neck, [0.0, 0.225, 0.0], [0.225; 3], look, skin.head);
    if let Some([front, side, top]) = skin.cap {
        add(
            neck,
            [0.0, 0.5, 0.0],
            [0.25, 0.06, 0.25],
            look,
            [side, side, top, top, front, side],
        );
        add(
            neck,
            [0.0, 0.455, 0.36],
            [0.25, 0.015, 0.11],
            look,
            [top; 6],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor() -> ActorRenderInstance {
        ActorRenderInstance {
            id: 1,
            kind_name: "base:mob_wanderer".into(),
            pos: [1.0, 1.0, 1.0],
            yaw: 0.0,
            half_width: 0.35,
            height: 1.8,
        }
    }

    fn skin(cap: bool) -> ActorSkin {
        ActorSkin {
            head: [1, 1, 2, 3, 4, 5],
            cap: cap.then_some([6, 7, 8]),
            torso: [9; 6],
            arm: 10,
            leg: 11,
            arm_pitch: [-1.3, -1.3],
        }
    }

    #[test]
    fn six_boxes_bare_and_eight_with_cap() {
        let (mut bare, mut capped) = (MeshPart::default(), MeshPart::default());
        push_humanoid(
            &mut bare,
            [1.0; 3],
            &actor(),
            &ActorAnim::default(),
            &skin(false),
            [0, 255],
        );
        push_humanoid(
            &mut capped,
            [1.0; 3],
            &actor(),
            &ActorAnim::default(),
            &skin(true),
            [0, 255],
        );
        assert_eq!(bare.vertices.len(), 6 * 24);
        assert_eq!(capped.vertices.len(), 8 * 24);
        assert_eq!(capped.indices.len(), 8 * 36);
    }

    #[test]
    fn head_front_tile_faces_the_yaw_direction() {
        let mut a = actor();
        a.yaw = std::f32::consts::FRAC_PI_2; // facing +X
        let mut part = MeshPart::default();
        push_humanoid(
            &mut part,
            [0.0; 3],
            &a,
            &ActorAnim::default(),
            &skin(false),
            [0, 255],
        );
        let front: Vec<_> = part.vertices.iter().filter(|v| v.tile == 4).collect();
        assert_eq!(front.len(), 4);
        assert!(front.iter().all(|v| v.pos[0] > 0.2 && v.normal == 0));
    }

    #[test]
    fn raised_arms_reach_forward_and_figure_fits_its_height() {
        let mut part = MeshPart::default();
        push_humanoid(
            &mut part,
            [0.0; 3],
            &actor(),
            &ActorAnim::default(),
            &skin(false),
            [0, 255],
        );
        let arm_z = part
            .vertices
            .iter()
            .filter(|v| v.tile == 10)
            .map(|v| v.pos[2])
            .fold(0.0_f32, f32::max);
        assert!(arm_z > 0.5, "arms point forward, got {arm_z}");
        let top = part
            .vertices
            .iter()
            .map(|v| v.pos[1])
            .fold(0.0_f32, f32::max);
        assert!((top - 1.8).abs() < 0.01);
    }
}
