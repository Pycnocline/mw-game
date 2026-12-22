//! 载具统一重力样本、原点与质心区分及实际物理步参考系采样测试（#2484）。
mod common;

use common::{at, run, slab, world, Land};
use mw_motion::{Pose, Quat};
use mw_physics::{frame_accel, UniformGravity};
use mw_vehicle::{Cell, Part};

#[test]
fn unified_gravity_sample_drives_free_fall_without_double_stacking() {
    let (land, mut w) = (Land::new(|_| false), world());
    // 关闭空气阻力以对照纯自由落体解析解（无动力、无阻尼、无浮力）。
    w.tune.air = 0.0;
    let g = UniformGravity::with_accel([0.0, -10.0, 0.0]).unwrap();
    w.set_gravity_field(g);
    let id = w
        .add(
            slab([3, 1, 3], Cell::block(1.0, 60.0)),
            &at(0.0, 100.0, 0.0),
        )
        .unwrap();
    // 首步建立锚点；后续每步实际加速度应接近 g = [0, -10, 0]。
    run(&mut w, &land, 30);
    let sample = w.frame_sample(id).unwrap();
    assert!((sample.gravity_local[1] + 10.0).abs() < 1e-4, "{sample:?}");
    assert!(
        (sample.origin_accel_local[1] + 10.0).abs() < 0.05,
        "{sample:?}"
    );
    // 自由落体舱内无旋转时，有效随体加速度 g - a₀ 应接近零，绝不叠加双份重力。
    let eff = frame_accel(&sample, [0.5, 1.0, 0.5], [0.0; 3]);
    assert!(eff[1].abs() < 0.05, "自由落体舱内不应叠双倍重力：{eff:?}");
    let pose = w.pose(id).unwrap();
    assert!((pose.velocity[1] + 5.0).abs() < 0.05, "{pose:?}");
    assert!((pose.at[1] - 98.75).abs() < 0.12, "{pose:?}");
}

#[test]
fn zero_gravity_sample_suspends_craft_and_gives_zero_effective_accel() {
    let (land, mut w) = (Land::new(|_| false), world());
    w.set_gravity_field(UniformGravity::zero());
    let id = w
        .add(slab([3, 1, 3], Cell::block(1.0, 60.0)), &at(0.0, 50.0, 0.0))
        .unwrap();
    run(&mut w, &land, 30);
    let sample = w.frame_sample(id).unwrap();
    assert_eq!(sample.gravity_local, [0.0; 3]);
    assert!(sample.origin_accel_local.iter().all(|v| v.abs() < 1e-4));
    let pose = w.pose(id).unwrap();
    assert!((pose.at[1] - 50.0).abs() < 1e-4, "{pose:?}");
}

#[test]
fn origin_velocity_and_center_of_mass_velocity_are_distinct_under_spin() {
    let (land, mut w) = (Land::new(|_| false), world());
    w.set_gravity_field(UniformGravity::zero());
    let mut g = slab([6, 1, 1], Cell::block(1.0, 60.0));
    g.set([5, 0, 0], Cell::part(5.0, 60.0, Part::Block));
    let spin = [0.0, 2.0, 0.0];
    let pose = Pose {
        at: [0.0, 10.0, 0.0],
        turn: Quat::IDENTITY,
        velocity: [0.0; 3],
        spin,
    };
    let id = w.add(g, &pose).unwrap();
    let oc = w.origin_and_center(id).unwrap();
    let dx = oc.origin[0] - oc.center[0];
    let dy = oc.origin[1] - oc.center[1];
    let dz = oc.origin[2] - oc.center[2];
    // v_origin = v_com + ω × (origin - com)
    let wxr = [
        oc.spin[1] * dz - oc.spin[2] * dy,
        oc.spin[2] * dx - oc.spin[0] * dz,
        oc.spin[0] * dy - oc.spin[1] * dx,
    ];
    for (i, w) in wxr.iter().enumerate() {
        let diff = (oc.origin_vel[i] - (oc.center_vel[i] + w)).abs();
        assert!(diff < 1e-4, "axis {i}: {oc:?}");
    }
    assert!(dx.abs() > 1.0, "原点应明显偏离质心：{oc:?}");
    assert!(
        (oc.origin_vel[2] - oc.center_vel[2]).abs() > 1.0,
        "旋转时原点与质心速度应不同：{oc:?}"
    );
    let _ = land;
}

#[test]
fn teleport_resets_motion_anchor_with_zero_false_acceleration() {
    let (land, mut w) = (Land::new(|_| false), world());
    w.set_gravity_field(UniformGravity::zero());
    let id = w
        .add(slab([3, 1, 3], Cell::block(1.0, 60.0)), &at(0.0, 20.0, 0.0))
        .unwrap();
    run(&mut w, &land, 5);
    // 瞬间传送并赋予大速度：传送后的首个采样加速度必须为零，不能跨间断做差。
    w.set_pose(
        id,
        &Pose {
            at: [500.0, 80.0, -300.0],
            velocity: [30.0, 0.0, 0.0],
            ..Pose::REST
        },
    )
    .unwrap();
    w.step(&land);
    let sample = w.frame_sample(id).unwrap();
    assert_eq!(sample.origin_accel_local, [0.0; 3]);
    assert_eq!(sample.spin_accel_local, [0.0; 3]);
}
