use mw_world::*;

const T: Tilt = Tilt {
    dir: 2,
    deg: 30,
    pivot: [16, 0, 16],
    shift: [0, 0, 0],
};

fn near(a: [f32; 3], b: [f32; 3]) {
    assert!((0..3).all(|k| (a[k] - b[k]).abs() < 1e-3), "{a:?} != {b:?}");
}

#[test]
fn the_top_leans_toward_the_direction_and_the_pivot_stays_put() {
    near(T.apply([16.0, 0.0, 16.0]), [16.0, 0.0, 16.0]);
    // 竖直往上 20 格，转 30° 往南（+z）倒：偏出 10，升到 17.32。
    near(T.apply([16.0, 20.0, 16.0]), [16.0, 17.3205, 26.0]);
    // 垂直于倒向的坐标不变。
    near(T.apply([20.0, 20.0, 16.0]), [20.0, 17.3205, 26.0]);
    let north = Tilt { dir: 0, ..T };
    near(north.apply([16.0, 20.0, 16.0]), [16.0, 17.3205, 6.0]);
}

#[test]
fn the_shift_moves_everything_after_the_turn() {
    let t = Tilt {
        shift: [0, 6, -10],
        ..T
    };
    near(t.apply([16.0, 0.0, 16.0]), [16.0, 6.0, 6.0]);
    assert!(!t.is_none());
    assert!(Tilt::NONE.is_none());
}

#[test]
fn turning_the_model_turns_direction_pivot_and_shift_together() {
    let t = Tilt {
        dir: 0,
        deg: 25,
        pivot: [16, 0, 16],
        shift: [0, 6, -10],
    };
    let probe = [14.0, 22.0, 13.0];
    // 模型转一圈回到自己；顺时针转 90°：北→东，点 (x, z) 变 (32 - z, x)。
    assert_eq!(t.rotated_y(4), t);
    let e = t.rotated_y(1);
    assert_eq!(e.dir, 1);
    let (p, q) = (
        t.apply(probe),
        e.apply([32.0 - probe[2], probe[1], probe[0]]),
    );
    near(q, [32.0 - p[2], p[1], p[0]]);
}

#[test]
fn bounds_cover_the_tilted_box_inside_the_cell() {
    let b = Aabb::new([12, 0, 12], [20, 28, 20]);
    let t = Tilt {
        dir: 1,
        deg: 40,
        pivot: [16, 0, 16],
        shift: [0, 0, 0],
    };
    let w = t.bounds(&b);
    assert!(w.max[0] > b.max[0], "顶端往东倒，东侧外包盒变大");
    assert!(w.min[0] <= b.min[0] && w.max[2] == b.max[2] && w.max[1] <= 32);
    assert_eq!(Tilt::NONE.bounds(&b), b);
}

#[test]
fn a_tilted_box_meshes_all_six_faces_and_validation_rejects_bad_tilts() {
    let tex = [5; 6];
    let part = |tilt| PartBox {
        aabb: Aabb::new([12, 0, 12], [20, 28, 20]),
        textures: tex,
        tilt,
        glow: false,
        flame: false,
    };
    assert!(PartsShape::new(vec![part(T)], None).is_ok());
    assert!(PartsShape::new(vec![part(Tilt { deg: 90, ..T })], None).is_err());
    assert!(PartsShape::new(vec![part(Tilt { dir: 4, ..T })], None).is_err());
    let shape = PartsShape::new(vec![part(T)], None).unwrap();
    assert_eq!(shape.rotated_y(1).boxes()[0].tilt.dir, 3);
    assert_eq!(shape.core_aabbs().len(), 1);
}
