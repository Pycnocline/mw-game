//! Conversion from a mesher's vertices to [`ChunkVertex`] data.
//!
//! A mesher that emits four vertices per quad (any order, any diagonal) can
//! hand its fields over as [`RawVertex`] and get texture corners that keep side
//! faces upright. The glue that maps a concrete world mesher's type onto
//! [`RawVertex`] lives in the client session layer, so this crate stays free
//! of world types.
use crate::voxel::mesh::MeshPart;
use crate::voxel::vertex::{flags, ChunkVertex, FASTEST_FLOW, FINE_UV_STEPS};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawVertex {
    pub pos: [f32; 3],
    /// Face index in the order of [`crate::voxel::vertex::NORMALS`].
    pub face: u8,
    pub texture: u16,
    pub ao: u8,
    pub sky_light: u8,
    pub block_light: u8,
    pub flags: u8,
    /// Texture coordinates over the whole tile, read only for
    /// [`flags::CARD`] quads; all others derive theirs from the position.
    /// On a water surface: how far it drops per block along +X and +Z.
    pub uv: [f32; 2],
}

/// Axis and sign that grows to the right when looking at a face from outside.
fn right_axis(face: u8) -> (usize, f32) {
    match face {
        0 => (2, -1.), // +X face: right is -Z
        1 => (2, 1.),
        4 => (0, 1.),
        5 => (0, -1.),
        _ => (0, 1.), // top and bottom faces: u along +X, v along +Z
    }
}

/// A card (leaf or flame) keeps its own texture coordinates, in 1/32 tile steps. The whole part
/// of `u` survives: grass cards keep their level there, see [`card_rank`].
fn card_vertex(v: &RawVertex) -> ChunkVertex {
    let step = |c: f32| (c * FINE_UV_STEPS).round().clamp(0., 255.) as u8;
    ChunkVertex {
        pos: v.pos,
        normal: v.face,
        u: step(v.uv[0]),
        v: step(v.uv[1]),
        tile: v.texture,
        block_light: v.block_light,
        sky_light: v.sky_light,
        ao: v.ao.min(3),
        flags: v.flags | flags::FINE_UV,
    }
}

/// A flow of `speed` blocks per second as a signed byte, full at [`FASTEST_FLOW`].
fn flow_step(speed: f32) -> u8 {
    (speed / FASTEST_FLOW * 127.).round().clamp(-127., 127.) as i8 as u8
}

/// The cover level from which on a grass card is drawn, 1 to 3. Tall plants are
/// always drawn and have 4; leaf clumps and petals have 0.
pub fn card_rank(v: &ChunkVertex) -> u8 {
    v.u / FINE_UV_STEPS as u8
}

/// Builds a part from quads (four consecutive vertices each) and a triangle
/// list. Texture coordinates are derived from the positions, in blocks: `u`
/// grows to the right and `v` downwards on side faces, and along +X and +Z on
/// top and bottom faces, both starting at 0 in the quad's own corner. A quad
/// spanning several blocks therefore repeats the tile once per block. A
/// trailing incomplete group gets zeros.
pub fn to_part(vertices: &[RawVertex], indices: &[u32]) -> MeshPart {
    let mut out = Vec::with_capacity(vertices.len());
    for quad in vertices.chunks(4) {
        if flags::is_card(quad[0].flags) || flags::is_flame(quad[0].flags) {
            out.extend(quad.iter().map(card_vertex));
            continue;
        }
        let whole = quad.len() == 4;
        let face = quad[0].face;
        let (u_axis, u_sign, v_axis, v_sign) = match face {
            2 | 3 => (0, 1., 2, 1.),
            _ => {
                let (a, s) = right_axis(face);
                (a, s, 1, -1.)
            }
        };
        let low = |axis: usize, sign: f32| {
            quad.iter()
                .map(|v| v.pos[axis] * sign)
                .fold(f32::MAX, f32::min)
        };
        let (min_u, min_v) = (low(u_axis, u_sign), low(v_axis, v_sign));
        // A quad that is not a block-aligned merge (a box of a multi-box model)
        // keeps its place inside the cell in 1/32 steps, so a narrow box samples
        // its own strip of the tile instead of collapsing to one texel.
        let fine = quad.len() == 4
            && quad
                .iter()
                .any(|v| v.pos.iter().any(|c| (c - c.round()).abs() > 1e-4));
        let steps = if fine { FINE_UV_STEPS } else { 1. };
        let (min_u, min_v) = if fine {
            (min_u.floor(), min_v.floor())
        } else {
            (min_u, min_v)
        };
        let coord = |v: &RawVertex, axis: usize, sign: f32, min: f32| {
            if whole {
                (((v.pos[axis] * sign - min) * steps).round() as i64).clamp(0, 255) as u8
            } else {
                0
            }
        };
        // At the edge of an ice sheet some corners of a water top are no liquid surface.
        let flows = |v: &RawVertex| v.flags & (flags::LIQUID | flags::EMISSIVE) == flags::LIQUID;
        let water = quad.iter().any(flows);
        let extra = if fine { flags::FINE_UV } else { 0 };
        for v in quad {
            let ([u, v_down], extra) = if flows(v) {
                (v.uv.map(flow_step), extra)
            } else if water {
                // The liquid corners take their texture from the position, so these do too.
                let step = |c: f32| c.round().clamp(0., 255.) as u8;
                ([step(v.pos[0]), step(v.pos[2])], 0)
            } else {
                let u = coord(v, u_axis, u_sign, min_u);
                ([u, coord(v, v_axis, v_sign, min_v)], extra)
            };
            out.push(ChunkVertex {
                pos: v.pos,
                normal: v.face,
                u,
                v: v_down,
                tile: v.texture,
                block_light: v.block_light,
                sky_light: v.sky_light,
                ao: v.ao.min(3),
                flags: v.flags | extra,
            });
        }
    }
    MeshPart {
        vertices: out,
        indices: indices.to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(face: u8, corners: [[f32; 3]; 4]) -> Vec<RawVertex> {
        corners
            .map(|pos| RawVertex {
                pos,
                face,
                texture: 7,
                ao: 9,
                sky_light: 200,
                block_light: 5,
                flags: 1,
                uv: [0.; 2],
            })
            .to_vec()
    }

    fn uvs(part: &MeshPart) -> Vec<[u8; 2]> {
        part.vertices.iter().map(|v| [v.u, v.v]).collect()
    }

    #[test]
    fn a_card_keeps_its_rank_in_u() {
        for rank in 0..=4u8 {
            let raw: Vec<RawVertex> = [0.25, 31. / 32., 31. / 32., 0.25]
                .map(|u| RawVertex {
                    pos: [0.; 3],
                    face: 2,
                    texture: 7,
                    ao: 0,
                    sky_light: 255,
                    block_light: 0,
                    flags: flags::CARD,
                    uv: [u + f32::from(rank), 0.5],
                })
                .to_vec();
            let part = to_part(&raw, &[]);
            assert!(part.vertices.iter().all(|v| card_rank(v) == rank));
            assert_eq!((part.vertices[1].u % 32, part.vertices[0].v), (31, 16));
        }
    }

    #[test]
    fn side_faces_put_v_zero_at_the_top_and_mirror_with_direction() {
        // +X face at x=1: vertices (z, y) = (0,0) (0,1) (1,1) (1,0). Right is -Z.
        let q = quad(0, [[1., 0., 0.], [1., 1., 0.], [1., 1., 1.], [1., 0., 1.]]);
        assert_eq!(
            uvs(&to_part(&q, &[0, 1, 2])),
            [[1, 1], [1, 0], [0, 0], [0, 1]]
        );
        // -X face is the mirror image: right is +Z.
        let q = quad(1, [[0., 0., 0.], [0., 1., 0.], [0., 1., 1.], [0., 0., 1.]]);
        assert_eq!(
            uvs(&to_part(&q, &[0, 1, 2])),
            [[0, 1], [0, 0], [1, 0], [1, 1]]
        );
    }

    #[test]
    fn merged_quads_count_blocks_and_data_is_carried_over() {
        // A 3 wide, 2 high -Z face (right is -X): x runs 4..1, y runs 5..7.
        let q = quad(5, [[4., 5., 0.], [4., 7., 0.], [1., 7., 0.], [1., 5., 0.]]);
        let part = to_part(&q, &[0, 1, 2, 0, 2, 3]);
        assert_eq!(uvs(&part), [[0, 2], [0, 0], [3, 0], [3, 2]]);
        let v = part.vertices[0];
        assert_eq!(
            (v.tile, v.ao, v.sky_light, v.block_light, v.flags, v.normal),
            (7, 3, 200, 5, 1, 5)
        );
        assert!(part.is_valid());
    }

    #[test]
    fn a_water_surface_carries_its_flow_instead_of_texture_corners() {
        let mut q = quad(2, [[0., 1., 0.], [0., 1., 1.], [1., 1., 1.], [1., 1., 0.]]);
        for v in &mut q {
            (v.flags, v.uv) = (flags::LIQUID, [FASTEST_FLOW, -9.]);
        }
        assert_eq!(uvs(&to_part(&q, &[]))[0], [127, -127i8 as u8]);
        q.iter_mut().for_each(|v| v.uv = [0.; 2]);
        assert!(uvs(&to_part(&q, &[])).iter().all(|uv| *uv == [0, 0]));
        // Corners pressed under ice are no liquid surface and follow the position.
        let mut edge = q.clone();
        edge.iter_mut().for_each(|v| v.pos[0] += 5.);
        edge[2].flags = 0;
        assert_eq!(uvs(&to_part(&edge, &[]))[1..3], [[0, 0], [6, 1]]);
        // Lava keeps its texture corners.
        q.iter_mut().for_each(|v| v.flags |= flags::EMISSIVE);
        assert_eq!(uvs(&to_part(&q, &[]))[2], [1, 1]);
    }

    #[test]
    fn top_face_uses_x_and_z() {
        let q = quad(2, [[0., 1., 0.], [0., 1., 2.], [4., 1., 2.], [4., 1., 0.]]);
        assert_eq!(
            uvs(&to_part(&q, &[0, 1, 2])),
            [[0, 0], [0, 2], [4, 2], [4, 0]]
        );
    }

    #[test]
    fn cards_keep_their_own_texture_coordinates() {
        let mut q = quad(
            2,
            [[0.1, 0., 0.], [1.7, 0., 0.3], [1.7, 1., 0.3], [0.1, 1., 0.]],
        );
        for (v, uv) in q
            .iter_mut()
            .zip([[0.25, 1.], [0.75, 1.], [0.75, 0.], [0.25, 0.]])
        {
            (v.flags, v.uv) = (flags::CARD, uv);
        }
        let part = to_part(&q, &[0, 1, 2, 0, 2, 3]);
        assert_eq!(uvs(&part), [[8, 32], [24, 32], [24, 0], [8, 0]]);
        assert!(part
            .vertices
            .iter()
            .all(|v| v.flags == flags::CARD | flags::FINE_UV));
    }

    #[test]
    fn every_water_tone_is_still_water_not_a_card() {
        for tone in 0..4u8 {
            assert!(!flags::is_card(tone << 4));
            assert!(!flags::is_card((tone << 4) | flags::LIQUID));
        }
        assert!(flags::is_card(flags::CARD | flags::FINE_UV));
    }

    #[test]
    fn incomplete_trailing_group_is_tolerated() {
        let q = quad(4, [[0., 0., 1.], [1., 0., 1.], [1., 1., 1.], [0., 1., 1.]]);
        assert_eq!(uvs(&to_part(&q[..3], &[])), [[0, 0]; 3]);
    }

    #[test]
    fn narrow_box_face_keeps_its_strip_of_the_cell() {
        // A 10/32-wide, 12/32-tall back (-z) face of a box inside the cell.
        let (x0, x1, y0, y1) = (0.25f32, 0.5625, 0.1875, 0.5); // seen from outside u runs against +x
        let q = quad(
            5,
            [[x1, y0, 0.0], [x0, y0, 0.0], [x0, y1, 0.0], [x1, y1, 0.0]],
        );
        let part = to_part(&q, &[0, 1, 2, 0, 2, 3]);
        assert!(part.vertices.iter().all(|v| v.flags & flags::FINE_UV != 0));
        let us: Vec<u8> = part.vertices.iter().map(|v| v.u).collect();
        let vs: Vec<u8> = part.vertices.iter().map(|v| v.v).collect();
        assert_eq!((us.iter().min(), us.iter().max()), (Some(&14), Some(&24)));
        assert_eq!((vs.iter().min(), vs.iter().max()), (Some(&16), Some(&26)));
    }
}
