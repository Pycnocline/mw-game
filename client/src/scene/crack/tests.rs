use super::*;

fn uv_span(verts: &[CrackVertex]) -> (f32, f32) {
    let (mut u0, mut u1, mut v0, mut v1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for v in verts {
        u0 = u0.min(v.uv[0]);
        u1 = u1.max(v.uv[0]);
        v0 = v0.min(v.uv[1]);
        v1 = v1.max(v.uv[1]);
    }
    (u1 - u0, v1 - v0)
}

#[test]
fn stage_mapping_covers_all_ten_stages_and_inactive_zero() {
    assert!(crack_overlay([0; 3], 0.0, &[FULL], None, [0.0, 1.0]).is_none());
    assert!(crack_overlay([0; 3], -0.2, &[FULL], None, [0.0, 1.0]).is_none());
    assert!(crack_overlay([0; 3], f32::NAN, &[FULL], None, [0.0, 1.0]).is_none());
    assert_eq!(
        crack_overlay([0; 3], 0.001, &[FULL], None, [0.0, 1.0])
            .unwrap()
            .stage,
        0
    );
    for expected in 0..10u8 {
        let f = expected as f32 * 0.1 + 0.05;
        let ov = crack_overlay([1, 2, 3], f, &[FULL], None, [0.0, 1.0]).unwrap();
        assert_eq!(ov.stage, expected);
    }
    assert_eq!(
        crack_overlay([0; 3], 1.0, &[FULL], None, [0.0, 1.0])
            .unwrap()
            .stage,
        9
    );
}

#[test]
fn full_block_builds_six_outward_offset_ccw_quads() {
    let cell = [2, 3, -4];
    let ov = crack_overlay(cell, 0.5, &[FULL], None, [0.3, 0.8]).unwrap();
    assert_eq!(ov.vertices.len(), 24);
    assert_eq!(ov.indices.len(), 36);
    for (face, &(n, _, _)) in FACES.iter().enumerate() {
        let v = &ov.vertices[face * 4..face * 4 + 4];
        let p = |k: usize| glam::Vec3::from_array(v[k].pos.map(|c| c as f32));
        let normal = glam::Vec3::new(n[0] as f32, n[1] as f32, n[2] as f32);
        let cross = (p(1) - p(0)).cross(p(2) - p(0));
        assert!(cross.dot(normal) > 0.0, "face {face} winding must be CCW");
        let center = cell.map(|c| c as f64 + 0.5);
        for vert in v {
            let rel = glam::DVec3::from_array(vert.pos) - glam::DVec3::from_array(center);
            assert!((rel.as_vec3().dot(normal) - (0.5 + SURFACE_OFFSET)).abs() < 1e-5);
            assert_eq!(vert.light, [0.3, 0.8]);
        }
    }
}

#[test]
fn sub_block_uvs_crop_proportionally_without_squashing() {
    let slab: LocalBox = ([0.0, 0.0, 0.0], [1.0, 0.5, 1.0]);
    let ov = crack_overlay([0, 0, 0], 0.4, &[slab], None, [0.0, 1.0]).unwrap();
    assert_eq!(ov.vertices.len(), 24);
    for (face, &(n, _, _)) in FACES.iter().enumerate() {
        let (du, dv) = uv_span(&ov.vertices[face * 4..face * 4 + 4]);
        let (min_s, max_s) = (du.min(dv), du.max(dv));
        if n[1] != 0 {
            assert!((min_s - 1.0).abs() < 1e-5 && (max_s - 1.0).abs() < 1e-5);
        } else {
            assert!((min_s - 0.5).abs() < 1e-5 && (max_s - 1.0).abs() < 1e-5);
        }
    }
}

#[test]
fn uv_orientation_is_deterministic_and_varies_across_faces_and_cells() {
    let a = crack_overlay([4, 5, 6], 0.6, &[FULL], None, [0.0, 1.0]).unwrap();
    let b = crack_overlay([4, 5, 6], 0.6, &[FULL], None, [0.0, 1.0]).unwrap();
    assert_eq!(a, b);
    let first_uv = |ov: &CrackOverlay| {
        (0..6)
            .map(|f| ov.vertices[f * 4].uv.map(|x| (x * 4.0) as i32))
            .collect::<Vec<_>>()
    };
    let c = crack_overlay([4, 5, 7], 0.6, &[FULL], None, [0.0, 1.0]).unwrap();
    assert_ne!(first_uv(&a), first_uv(&c));
}

#[test]
fn transform_rotates_and_offsets_all_vertices() {
    let rot = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let shift = [10.0, -2.0, 5.0];
    let mat = Mat4::from_rotation_translation(rot, glam::Vec3::from_array(shift));
    let plain = crack_overlay([0; 3], 0.7, &[FULL], None, [0.0, 1.0]).unwrap();
    let turned = crack_overlay([0; 3], 0.7, &[FULL], Some(mat), [0.0, 1.0]).unwrap();
    for (p, t) in plain.vertices.iter().zip(&turned.vertices) {
        let expected = rot.as_dquat() * glam::DVec3::from_array(p.pos)
            + glam::DVec3::from_array(shift.map(f64::from));
        assert!((glam::DVec3::from_array(t.pos) - expected).length() < 1e-5);
        assert_eq!(p.uv, t.uv);
    }
}
