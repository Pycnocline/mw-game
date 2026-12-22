//! Skirts for coarse chunk meshes. A coarse chunk's top faces sit at a different
//! height than the fine chunk next to it, which opens a crack. Every top-face
//! edge on the chunk boundary gets a vertical strip hanging below it, with the
//! top face's tile and light, so the crack shows terrain instead of sky.
use crate::voxel::convert::RawVertex;

/// Chunk edge length in blocks.
const SIZE: f32 = 16.;

/// Face index of the boundary plane an edge lies on, if any: x=0, x=16, z=0, z=16.
fn boundary_face(a: [f32; 3], b: [f32; 3]) -> Option<u8> {
    let on = |axis: usize, at: f32| a[axis] == at && b[axis] == at;
    if on(0, 0.) {
        Some(1)
    } else if on(0, SIZE) {
        Some(0)
    } else if on(2, 0.) {
        Some(5)
    } else if on(2, SIZE) {
        Some(4)
    } else {
        None
    }
}

/// Outward normal of a side face index (+X, -X, +Y, -Y, +Z, -Z).
fn normal(face: u8) -> [f32; 3] {
    let mut n = [0.; 3];
    n[usize::from(face / 2)] = if face % 2 == 0 { 1. } else { -1. };
    n
}

/// Appends skirts of height `depth` to a mesh of quads (four vertices each) and
/// its triangle list. Only quads facing up get skirts.
pub fn add_skirts(vertices: &mut Vec<RawVertex>, indices: &mut Vec<u32>, depth: f32) {
    let tops: Vec<[RawVertex; 4]> = vertices
        .chunks_exact(4)
        .filter(|q| q[0].face == 2)
        .map(|q| [q[0], q[1], q[2], q[3]])
        .collect();
    for quad in tops {
        for i in 0..4 {
            let (a, b) = (quad[i], quad[(i + 1) % 4]);
            let Some(face) = boundary_face(a.pos, b.pos) else {
                continue;
            };
            let drop = |v: RawVertex| RawVertex {
                pos: [v.pos[0], v.pos[1] - depth, v.pos[2]],
                face,
                ao: 0,
                ..v
            };
            let (top_a, top_b) = (
                RawVertex { face, ao: 0, ..a },
                RawVertex { face, ao: 0, ..b },
            );
            let mut corners = [top_a, drop(a), drop(b), top_b];
            // Counter-clockwise seen from outside.
            let e = |p: usize, q: usize| {
                std::array::from_fn::<f32, 3, _>(|k| corners[q].pos[k] - corners[p].pos[k])
            };
            let (u, v) = (e(0, 1), e(0, 2));
            let cross = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let n = normal(face);
            if cross.iter().zip(n).map(|(c, n)| c * n).sum::<f32>() < 0. {
                corners.swap(1, 3);
            }
            let base = vertices.len() as u32;
            vertices.extend(corners);
            indices.extend([0, 1, 2, 0, 2, 3].map(|k| base + k));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn top(corners: [[f32; 3]; 4]) -> Vec<RawVertex> {
        corners
            .map(|pos| RawVertex {
                pos,
                face: 2,
                texture: 3,
                ao: 2,
                sky_light: 200,
                block_light: 4,
                flags: 0,
                uv: [0.; 2],
            })
            .to_vec()
    }

    #[test]
    fn only_boundary_edges_of_top_quads_get_skirts() {
        // Quad covering x 0..4, z 4..8: only the x=0 edge is on the boundary.
        let mut v = top([[0., 8., 4.], [0., 8., 8.], [4., 8., 8.], [4., 8., 4.]]);
        let mut i = vec![0, 1, 2, 0, 2, 3];
        add_skirts(&mut v, &mut i, 4.);
        assert_eq!(v.len(), 8);
        assert_eq!(i.len(), 12);
        assert!(v[4..]
            .iter()
            .all(|s| s.face == 1 && s.ao == 0 && s.texture == 3));
        let ys: Vec<f32> = v[4..].iter().map(|s| s.pos[1]).collect();
        assert_eq!(ys.iter().cloned().fold(f32::MAX, f32::min), 4.);
        assert_eq!(ys.iter().cloned().fold(f32::MIN, f32::max), 8.);
    }

    #[test]
    fn interior_quads_and_side_quads_get_none() {
        let mut v = top([[4., 8., 4.], [4., 8., 8.], [8., 8., 8.], [8., 8., 4.]]);
        let mut i = vec![0, 1, 2, 0, 2, 3];
        add_skirts(&mut v, &mut i, 4.);
        assert_eq!(v.len(), 4);
    }

    #[test]
    fn skirt_faces_outward() {
        for (corners, face) in [
            (
                [[0., 8., 0.], [0., 8., 16.], [1., 8., 16.], [1., 8., 0.]],
                1u8,
            ),
            (
                [[15., 8., 0.], [15., 8., 16.], [16., 8., 16.], [16., 8., 0.]],
                0,
            ),
            (
                [[0., 8., 0.], [0., 8., 1.], [16., 8., 1.], [16., 8., 0.]],
                5,
            ),
            (
                [[0., 8., 15.], [0., 8., 16.], [16., 8., 16.], [16., 8., 15.]],
                4,
            ),
        ] {
            let mut v = top(corners);
            let mut i = vec![0, 1, 2, 0, 2, 3];
            add_skirts(&mut v, &mut i, 2.);
            assert!(v[4..].chunks(4).any(|q| q[0].face == face), "face {face}");
            for s in v[4..].chunks(4) {
                let n = normal(s[0].face);
                let p = |k: usize| s[k].pos;
                let d = |k: usize| std::array::from_fn::<f32, 3, _>(|c| p(k)[c] - p(0)[c]);
                let (a, b) = (d(1), d(2));
                let c = [
                    a[1] * b[2] - a[2] * b[1],
                    a[2] * b[0] - a[0] * b[2],
                    a[0] * b[1] - a[1] * b[0],
                ];
                assert!(c.iter().zip(n).map(|(c, n)| c * n).sum::<f32>() > 0.);
            }
        }
    }
}
