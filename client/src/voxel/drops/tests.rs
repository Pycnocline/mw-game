use super::*;

fn cube(pos: [f32; 3]) -> DropInstance {
    DropInstance {
        pos,
        yaw: 0.,
        lift: 0.,
        shape: DropShape::Cube {
            tiles: [1, 2, 3, 4, 5, 6],
        },
        copies: 1,
        block_light: 10,
        sky_light: 200,
    }
}

#[test]
fn a_cube_is_six_quads_with_its_own_tile_per_face() {
    let m = &drop_meshes(&[cube([8., 1., 8.])], 1)[0];
    assert_eq!((m.opaque.vertices.len(), m.opaque.indices.len()), (24, 36));
    assert!(m.opaque.is_valid());
    for (face, tile) in [1u16, 2, 3, 4, 5, 6].iter().enumerate() {
        assert!(m.opaque.vertices[face * 4..face * 4 + 4]
            .iter()
            .all(|v| v.tile == *tile));
    }
    assert!(m
        .opaque
        .vertices
        .iter()
        .all(|v| v.block_light == 10 && v.sky_light == 200));
}

#[test]
fn triangles_face_outward_at_any_yaw() {
    for yaw in [0., 0.7, 2.5, -1.3] {
        let mut d = cube([8., 1., 8.]);
        d.yaw = yaw;
        let m = &drop_meshes(&[d], 1)[0];
        let centre = [8., 1. + CUBE_SIZE / 2., 8.];
        for tri in m.opaque.indices.chunks(3) {
            let p = |i: usize| m.opaque.vertices[tri[i] as usize].pos;
            let (a, b, c) = (p(0), p(1), p(2));
            let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let n = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let out = [a[0] - centre[0], a[1] - centre[1], a[2] - centre[2]];
            assert!(
                n[0] * out[0] + n[1] * out[1] + n[2] * out[2] > 0.,
                "yaw {yaw}"
            );
        }
    }
}

#[test]
fn spinning_moves_the_corners_but_not_the_centre() {
    let (a, b) = (
        cube([8., 1., 8.]),
        DropInstance {
            yaw: 0.6,
            ..cube([8., 1., 8.])
        },
    );
    let (ma, mb) = (&drop_meshes(&[a], 1)[0], &drop_meshes(&[b], 1)[0]);
    assert_ne!(ma.opaque.vertices[0].pos, mb.opaque.vertices[0].pos);
    let mean = |m: &ChunkMesh| {
        let n = m.opaque.vertices.len() as f32;
        (0..3)
            .map(|i| m.opaque.vertices.iter().map(|v| v.pos[i]).sum::<f32>() / n)
            .collect::<Vec<_>>()
    };
    for (x, y) in mean(ma).iter().zip(mean(mb)) {
        assert!((x - y).abs() < 1e-4);
    }
}

#[test]
fn lift_raises_the_model_and_stacks_grow_with_count() {
    let low = &drop_meshes(&[cube([8., 1., 8.])], 1)[0];
    let high = &drop_meshes(
        &[DropInstance {
            lift: 0.3,
            ..cube([8., 1., 8.])
        }],
        1,
    )[0];
    assert!((high.opaque.vertices[0].pos[1] - low.opaque.vertices[0].pos[1] - 0.3).abs() < 1e-5);
    let pile = &drop_meshes(
        &[DropInstance {
            copies: copies_for(40),
            ..cube([8., 1., 8.])
        }],
        1,
    )[0];
    assert_eq!(pile.opaque.vertices.len(), 24 * 4);
    assert_eq!([1, 2, 16, 32, 64].map(copies_for), [1, 2, 3, 4, 5]);
}

#[test]
fn sprites_are_thin_and_drops_group_by_chunk() {
    let s = DropInstance {
        shape: DropShape::Sprite { tile: 9 },
        ..cube([20., 1., 3.])
    };
    let meshes = drop_meshes(&[s, cube([8., 1., 8.]), cube([9., 1., 9.])], 7);
    assert_eq!(meshes.len(), 2);
    let sprite = meshes.iter().find(|m| m.key == [1, 0, 0]).unwrap();
    assert_eq!(sprite.revision, 7);
    let zs: Vec<f32> = sprite.opaque.vertices.iter().map(|v| v.pos[2]).collect();
    let depth =
        zs.iter().cloned().fold(f32::MIN, f32::max) - zs.iter().cloned().fold(f32::MAX, f32::min);
    assert!((depth - SPRITE_THICKNESS).abs() < 1e-5);
    assert!(sprite
        .opaque
        .vertices
        .iter()
        .all(|v| v.tile == 9 && (-1. ..17.).contains(&v.pos[0])));
    assert_eq!(
        meshes
            .iter()
            .find(|m| m.key == [0, 0, 0])
            .unwrap()
            .opaque
            .vertices
            .len(),
        48
    );
}

#[test]
fn spin_and_bob_are_periodic_and_stay_small() {
    assert!(spin(1000.) < std::f32::consts::TAU);
    assert!((0.0..0.2).contains(&bob(0.)) && (0.0..0.2).contains(&bob(7.3)));
}
