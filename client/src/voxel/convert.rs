//! Conversion from a mesher's vertices to [`ChunkVertex`] data.
//!
//! A mesher that emits four vertices per quad (any order, any diagonal) can
//! hand its fields over as [`RawVertex`] and get texture corners that keep side
//! faces upright. The glue that maps a concrete world mesher's type onto
//! [`RawVertex`] lives in the client session layer, so this crate stays free
//! of world types.
use crate::voxel::mesh::MeshPart;
use crate::voxel::vertex::ChunkVertex;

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

/// Builds a part from quads (four consecutive vertices each) and a triangle
/// list. A trailing incomplete group keeps corner 0.
pub fn to_part(vertices: &[RawVertex], indices: &[u32]) -> MeshPart {
    let mut out = Vec::with_capacity(vertices.len());
    for quad in vertices.chunks(4) {
        let whole = quad.len() == 4;
        let face = quad[0].face;
        let (u_axis, u_sign, v_axis) = match face {
            2 | 3 => (0, 1., 2),
            _ => {
                let (a, s) = right_axis(face);
                (a, s, 1)
            }
        };
        let top = |axis: usize, sign: f32| {
            quad.iter()
                .map(|v| v.pos[axis] * sign)
                .fold(f32::MIN, f32::max)
        };
        let (max_u, max_v) = (top(u_axis, u_sign), top(v_axis, 1.));
        for v in quad {
            let u_bit = whole && v.pos[u_axis] * u_sign == max_u;
            let v_bit = whole && v.pos[v_axis] == max_v;
            out.push(ChunkVertex {
                pos: v.pos,
                normal: v.face,
                corner: u_bit as u8 | (v_bit as u8) << 1,
                tile: v.texture,
                block_light: v.block_light,
                sky_light: v.sky_light,
                ao: v.ao.min(3),
                flags: v.flags,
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
            })
            .to_vec()
    }

    fn corners(part: &MeshPart) -> Vec<u8> {
        part.vertices.iter().map(|v| v.corner).collect()
    }

    #[test]
    fn side_faces_keep_up_as_v_and_mirror_with_direction() {
        // +X face at x=1: vertices (z, y) = (0,0) (0,1) (1,1) (1,0). Right is -Z.
        let q = quad(0, [[1., 0., 0.], [1., 1., 0.], [1., 1., 1.], [1., 0., 1.]]);
        assert_eq!(corners(&to_part(&q, &[0, 1, 2, 0, 2, 3])), vec![1, 3, 2, 0]);
        // -X face is the mirror image: right is +Z.
        let q = quad(1, [[0., 0., 0.], [0., 1., 0.], [0., 1., 1.], [0., 0., 1.]]);
        assert_eq!(corners(&to_part(&q, &[0, 1, 2])), vec![0, 2, 3, 1]);
    }

    #[test]
    fn top_face_uses_x_and_z_and_data_is_carried_over() {
        let q = quad(2, [[0., 1., 0.], [0., 1., 1.], [1., 1., 1.], [1., 1., 0.]]);
        let part = to_part(&q, &[0, 1, 2]);
        assert_eq!(corners(&part), vec![0, 2, 3, 1]);
        let v = part.vertices[0];
        assert_eq!(
            (v.tile, v.ao, v.sky_light, v.block_light, v.flags, v.normal),
            (7, 3, 200, 5, 1, 2)
        );
        assert!(part.is_valid());
    }

    #[test]
    fn incomplete_trailing_group_is_tolerated() {
        let q = quad(4, [[0., 0., 1.], [1., 0., 1.], [1., 1., 1.], [0., 1., 1.]]);
        let part = to_part(&q[..3], &[]);
        assert_eq!(corners(&part), vec![0, 0, 0]);
    }
}
