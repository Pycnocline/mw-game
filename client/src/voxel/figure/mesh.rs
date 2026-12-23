//! 把姿势套到骨架上，拼成网格。

use super::gait::Pose;
use super::style::{Bone, Style, TILE_NAMES, UNIT};
use super::Person;
use crate::voxel::drops::{DropShape, FACES};
use crate::voxel::held::{self, Quad};
use crate::voxel::mesh::{ChunkMesh, MeshPart};
use crate::voxel::vertex::{flags, turned_normal, ChunkVertex, FINE_UV_STEPS};
use crate::voxel::CHUNK;
use glam::{Affine3A, Quat, Vec3};
use std::collections::BTreeMap;
use std::f32::consts::PI;

/// 一个要画的人。
#[derive(Clone, Debug)]
pub struct FigureDraw {
    pub person: Person,
    pub pose: Pose,
    pub style: Style,
    /// 按 [`TILE_NAMES`] 顺序的驻留贴图槽。
    pub tiles: [u16; TILE_NAMES.len()],
    /// 所在位置的方块光与天光，0..=255。
    pub block_light: u8,
    pub sky_light: u8,
    /// 手持物品按图标挤出的轮廓（[`held::slab`]），手坐标系；拿方块时不用。
    pub held_outline: Vec<Quad>,
}

/// 一只方块的六面贴图，顺序同 [`FACES`]：+X、-X、+Y、-Y、+Z（背后）、-Z（正面）。
pub(in crate::voxel) struct Skin {
    pub tiles: [u16; 6],
    pub glow: bool,
}

pub(in crate::voxel) fn push_box(
    out: &mut MeshPart,
    at: Affine3A,
    half: Vec3,
    skin: &Skin,
    light: [u8; 2],
) {
    const UV: [[u8; 2]; 4] = [[0, 1], [1, 1], [1, 0], [0, 0]];
    for (face, (n, r, u)) in FACES.iter().enumerate() {
        let (n, r, u) = (Vec3::from(*n), Vec3::from(*r), Vec3::from(*u));
        let normal = turned_normal(at.transform_vector3(n));
        let base = out.vertices.len() as u32;
        for (k, (sr, su)) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
            .into_iter()
            .enumerate()
        {
            let corner = (n + r * sr + u * su) * half;
            out.vertices.push(ChunkVertex {
                pos: at.transform_point3(corner).to_array(),
                normal,
                u: UV[k][0],
                v: UV[k][1],
                tile: skin.tiles[face],
                block_light: if skin.glow { 255 } else { light[0] },
                sky_light: light[1],
                ao: 0,
                flags: if skin.glow { flags::EMISSIVE } else { 0 },
            });
        }
        out.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

/// 绕 `joint` 转 `q`。
fn about(joint: Vec3, q: Quat) -> Affine3A {
    Affine3A::from_translation(joint) * Affine3A::from_quat(q) * Affine3A::from_translation(-joint)
}

/// 每根骨头从站直到当前姿势的变换，下标同 [`Bone`]。
fn skeleton(pose: &Pose) -> [Affine3A; Bone::COUNT] {
    let at = |x: f32, y: f32| Vec3::new(x, y, 0.) * UNIT;
    let x = Quat::from_rotation_x;
    let hips = Affine3A::from_translation(Vec3::Y * -pose.drop) * about(at(0., 31.), x(pose.prone));
    let torso = hips * about(at(0., 33.), x(pose.lean));
    let neck = Quat::from_rotation_y(-pose.head[0]) * x(pose.head[1]);
    let mut bones = [hips; Bone::COUNT];
    bones[Bone::Torso as usize] = torso;
    bones[Bone::Head as usize] = torso * about(at(0., 55.), neck);
    for (i, side) in [-1.0_f32, 1.0].into_iter().enumerate() {
        let swing = Quat::from_rotation_z(side * pose.spread[i]) * x(pose.shoulder[i]);
        let arm = torso * about(at(side * 11.5, 53.), swing);
        bones[Bone::ArmL as usize + i] = arm;
        bones[Bone::ForeL as usize + i] = arm * about(at(side * 11.8, 42.), x(pose.elbow[i]));
        // 下沉时脚仍踩在地上：腿不跟着胯往下挪，只弯。
        let leg = hips * about(at(side * 4.5, 31.), x(pose.hip[i]));
        bones[Bone::ThighL as usize + i] = leg;
        bones[Bone::ShinL as usize + i] = leg * about(at(side * 4.5, 16.5), x(pose.knee[i]));
    }
    bones
}

/// 手里的东西。模型与第一人称的手共用 [`held`]：原点在握点，+Y 向上，+Z 朝前。
fn push_held(out: &mut MeshPart, forearm: Affine3A, d: &FigureDraw, light: [u8; 2]) {
    let Some(shape) = d.person.held else { return };
    let (tiles, quads) = match shape {
        DropShape::Cube { tiles } => (tiles, held::cube()),
        DropShape::Sprite { tile } => ([tile; 6], d.held_outline.clone()),
    };
    // 手坐标系朝 +Z，人朝 -Z，转半圈接在右前臂末端。
    let grip = Affine3A::from_rotation_translation(
        Quat::from_rotation_y(PI),
        Vec3::new(11.8, 29.5, -2.) * UNIT,
    );
    let at = forearm * grip;
    for q in &quads {
        let normal = turned_normal(at.transform_vector3(Vec3::from(q.normal)));
        let base = out.vertices.len() as u32;
        for (pos, uv) in q.pos.iter().zip(q.uv) {
            let [u, v] = uv.map(|t| (t * FINE_UV_STEPS).round() as u8);
            out.vertices.push(ChunkVertex {
                pos: at.transform_point3(Vec3::from(*pos)).to_array(),
                normal,
                u,
                v,
                tile: tiles[usize::from(q.image).min(5)],
                block_light: light[0],
                sky_light: light[1],
                ao: 0,
                flags: flags::FINE_UV,
            });
        }
        out.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

fn push_figure(out: &mut MeshPart, feet: Vec3, d: &FigureDraw) {
    let p = &d.person;
    let light = [d.block_light, d.sky_light];
    let root =
        Affine3A::from_rotation_translation(p.turn * Quat::from_rotation_y(-d.pose.yaw), feet);
    let bones = skeleton(&d.pose);
    for part in d.style.parts() {
        let (lo, hi) = (Vec3::from(part.lo) * UNIT, Vec3::from(part.hi) * UNIT);
        let tile = |t: super::style::Tile| d.tiles[t as usize];
        let mut tiles = [tile(part.all); 6];
        for (face, own) in [(2, part.top), (4, part.back), (5, part.front)] {
            if let Some(t) = own {
                tiles[face] = tile(t);
            }
        }
        let at = root * bones[part.bone as usize] * Affine3A::from_translation((lo + hi) / 2.);
        let skin = Skin {
            tiles,
            glow: part.glow,
        };
        push_box(out, at, (hi - lo) / 2., &skin, light);
    }
    push_held(out, root * bones[Bone::ForeL as usize + 1], d, light);
}

/// 所有人的网格，按所在区块分组；`revision` 每次要比上次大。
pub fn figure_meshes(figures: &[FigureDraw], revision: u64) -> Vec<ChunkMesh> {
    let mut by_chunk: BTreeMap<[i32; 3], ChunkMesh> = BTreeMap::new();
    for d in figures {
        let key = d
            .person
            .feet
            .to_array()
            .map(|v| (v / CHUNK as f32).floor() as i32);
        let origin = Vec3::from(key.map(|k| (k * CHUNK) as f32));
        let mesh = by_chunk.entry(key).or_insert_with(|| ChunkMesh {
            key: key.map(i64::from),
            revision,
            ..ChunkMesh::default()
        });
        push_figure(&mut mesh.opaque, d.person.feet - origin, d);
    }
    by_chunk.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(style: Style, person: Person, pose: Pose) -> FigureDraw {
        FigureDraw {
            person,
            pose,
            style,
            tiles: std::array::from_fn(|i| i as u16 + 1),
            block_light: 0,
            sky_light: 255,
            held_outline: Vec::new(),
        }
    }

    fn span(d: &FigureDraw) -> [Vec3; 2] {
        let mesh = &figure_meshes(std::slice::from_ref(d), 1)[0];
        let points = mesh.opaque.vertices.iter().map(|v| Vec3::from(v.pos));
        points.fold([Vec3::MAX, Vec3::MIN], |[a, b], p| [a.min(p), b.max(p)])
    }

    #[test]
    fn every_style_stands_on_its_feet_and_fits_the_hitbox_height() {
        for style in Style::ALL {
            let d = draw(style, Person::standing(1, Vec3::ONE, 0.), Pose::default());
            let [lo, hi] = span(&d);
            assert!((lo.y - 1.).abs() < 1e-3, "{style:?} 脚底 {}", lo.y);
            assert!(
                (1.7..=1.9).contains(&(hi.y - 1.)),
                "{style:?} 高 {}",
                hi.y - 1.
            );
        }
    }

    #[test]
    fn face_follows_the_look_and_hangs_down_on_the_far_side_of_a_ring() {
        let mut p = Person::standing(1, Vec3::new(4., 4., 4.), FRAC_PI_2);
        let pose = Pose {
            yaw: FRAC_PI_2,
            ..Pose::default()
        };
        let face = super::super::style::Tile::Face as u16 + 1;
        let mesh = &figure_meshes(&[draw(Style::Smith, p, pose)], 1)[0];
        let front = mesh.opaque.vertices.iter().find(|v| v.tile == face);
        assert!(front.unwrap().pos[0] > 4., "朝东时脸在东边");
        p.turn = Quat::from_rotation_z(std::f32::consts::PI);
        p.feet = Vec3::new(4., 12., 4.);
        let [_, hi] = span(&draw(Style::Smith, p, pose));
        assert!(hi.y <= 12.01);
    }

    use std::f32::consts::FRAC_PI_2;
}
