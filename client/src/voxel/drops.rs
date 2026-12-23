//! Dropped items drawn as small spinning models.
//!
//! Plain data and pure functions, like the rest of this module: the producer
//! (the play layer) describes each drop as a [`DropInstance`] and
//! [`drop_meshes`] turns the list into ordinary [`ChunkMesh`] values grouped by
//! the chunk each drop floats in, so the backend culls and draws them through
//! the same path as terrain. Block drops are small cubes textured with the
//! block's real tiles; item drops are thin flat sprites showing one icon.

use crate::voxel::mesh::{ChunkMesh, MeshPart};
use crate::voxel::vertex::{ChunkVertex, NORMALS};
use crate::voxel::CHUNK;
use std::collections::BTreeMap;

/// What a drop looks like. Tiles are resident texture-array slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropShape {
    /// A block: one tile per face in [`NORMALS`] order (+X, -X, +Y, -Y, +Z, -Z).
    Cube { tiles: [u16; 6] },
    /// A flat item: one icon, drawn on both sides with a thin edge.
    Sprite { tile: u16 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DropInstance {
    /// Where the drop rests: the middle of its underside, in world blocks.
    pub pos: [f32; 3],
    /// Rotation around the Y axis, radians. See [`spin`].
    pub yaw: f32,
    /// Extra height above `pos`, blocks. See [`bob`].
    pub lift: f32,
    pub shape: DropShape,
    /// How many models to stack for a pile, 1 to 5. See [`copies_for`].
    pub copies: u8,
    /// Light at the drop, 0..=255 each.
    pub block_light: u8,
    pub sky_light: u8,
}

/// Edge length of a block drop.
pub const CUBE_SIZE: f32 = 0.25;
/// Width and height of an item sprite, and its thickness.
pub const SPRITE_SIZE: f32 = 0.5;
pub const SPRITE_THICKNESS: f32 = 1. / 16.;

/// Rotation angle for a drop of the given age in seconds.
pub fn spin(age: f32) -> f32 {
    (age * 1.2) % std::f32::consts::TAU
}

/// Hover height for a drop of the given age in seconds: a slow bob around a
/// small lift off the ground.
pub fn bob(age: f32) -> f32 {
    0.12 + (age * 2.0).sin() * 0.04
}

/// Models to draw for a stack of `count` items.
pub fn copies_for(count: u32) -> u8 {
    match count {
        0 | 1 => 1,
        2..=15 => 2,
        16..=31 => 3,
        32..=47 => 4,
        _ => 5,
    }
}

/// Offsets of the stacked models, blocks.
const STACK: [[f32; 3]; 5] = [
    [0., 0., 0.],
    [0.10, 0.03, 0.07],
    [-0.08, 0.06, 0.10],
    [0.06, 0.09, -0.10],
    [-0.10, 0.12, -0.06],
];

/// Face frames `(normal, right, up)` with `right x up = normal`, so corners
/// taken as (-r,-u) (+r,-u) (+r,+u) (-r,+u) wind counter-clockwise from outside.
pub(crate) const FACES: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
    ([1., 0., 0.], [0., 0., -1.], [0., 1., 0.]),
    ([-1., 0., 0.], [0., 0., 1.], [0., 1., 0.]),
    ([0., 1., 0.], [1., 0., 0.], [0., 0., -1.]),
    ([0., -1., 0.], [1., 0., 0.], [0., 0., 1.]),
    ([0., 0., 1.], [1., 0., 0.], [0., 1., 0.]),
    ([0., 0., -1.], [-1., 0., 0.], [0., 1., 0.]),
];

fn rotate_y(v: [f32; 3], yaw: f32) -> [f32; 3] {
    let (s, c) = yaw.sin_cos();
    [v[0] * c + v[2] * s, v[1], -v[0] * s + v[2] * c]
}

/// The axis normal closest to `n`, as an index into [`NORMALS`].
pub(crate) fn nearest_normal(n: [f32; 3]) -> u8 {
    let dot = |a: &[i32; 3]| a[0] as f32 * n[0] + a[1] as f32 * n[1] + a[2] as f32 * n[2];
    (0..6)
        .max_by(|&a, &b| {
            dot(&NORMALS[a])
                .total_cmp(&dot(&NORMALS[b]))
                .then(b.cmp(&a))
        })
        .unwrap_or(0) as u8
}

/// Adds a box centred on `centre` (relative to the chunk origin), turned by `yaw`.
pub(crate) fn push_box(
    part: &mut MeshPart,
    centre: [f32; 3],
    half: [f32; 3],
    yaw: f32,
    tiles: [u16; 6],
    light: [u8; 2],
) {
    const UV: [[u8; 2]; 4] = [[0, 1], [1, 1], [1, 0], [0, 0]];
    for (face, (n, r, u)) in FACES.iter().enumerate() {
        let extent = |axis: &[f32; 3]| axis.iter().zip(half).map(|(a, h)| a.abs() * h).sum::<f32>();
        let (depth, er, eu) = (extent(n), extent(r), extent(u));
        let normal = nearest_normal(rotate_y(*n, yaw));
        let base = part.vertices.len() as u32;
        for (k, (sr, su)) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
            .into_iter()
            .enumerate()
        {
            let local: [f32; 3] =
                std::array::from_fn(|i| n[i] * depth + r[i] * sr * er + u[i] * su * eu);
            let w = rotate_y(local, yaw);
            part.vertices.push(ChunkVertex {
                pos: [centre[0] + w[0], centre[1] + w[1], centre[2] + w[2]],
                normal,
                u: UV[k][0],
                v: UV[k][1],
                tile: tiles[face],
                block_light: light[0],
                sky_light: light[1],
                ao: 0,
                flags: 0,
            });
        }
        part.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

/// Meshes for every drop, one [`ChunkMesh`] per chunk that holds any. Give
/// each call a larger `revision` than the last so the backend replaces them.
pub fn drop_meshes(drops: &[DropInstance], revision: u64) -> Vec<ChunkMesh> {
    let mut by_chunk: BTreeMap<[i32; 3], ChunkMesh> = BTreeMap::new();
    for d in drops {
        let key = d.pos.map(|v| (v / CHUNK as f32).floor() as i32);
        let origin = key.map(|k| (k * CHUNK) as f32);
        let mesh = by_chunk.entry(key).or_insert_with(|| ChunkMesh {
            key: key.map(i64::from),
            revision,
            ..ChunkMesh::default()
        });
        let (half, tiles) = match d.shape {
            DropShape::Cube { tiles } => ([CUBE_SIZE / 2.; 3], tiles),
            DropShape::Sprite { tile } => (
                [SPRITE_SIZE / 2., SPRITE_SIZE / 2., SPRITE_THICKNESS / 2.],
                [tile; 6],
            ),
        };
        for off in STACK.iter().take(usize::from(d.copies.clamp(1, 5))) {
            let centre = [
                d.pos[0] - origin[0] + off[0],
                d.pos[1] - origin[1] + d.lift + half[1] + off[1],
                d.pos[2] - origin[2] + off[2],
            ];
            push_box(
                &mut mesh.opaque,
                centre,
                half,
                d.yaw,
                tiles,
                [d.block_light, d.sky_light],
            );
        }
    }
    by_chunk.into_values().collect()
}

#[cfg(test)]
mod tests;
