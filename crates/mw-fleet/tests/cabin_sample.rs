//! 车队实际物理步采样测试：不读 `shown` 插值，不跨冻结/卸载/传送做差，朝向变换一致（#2484）。
mod common;

use common::{Yard, CAR};
use mw_fleet::{Controls, Heading, UniformGravity};

#[test]
fn frame_sample_ignores_shown_blend_and_resets_on_anchor_clear() {
    let mut y = Yard::new();
    let g = UniformGravity::with_accel([0.0, -10.0, 0.0]).unwrap();
    y.fleet.set_gravity_field(g);
    let core = y.car(CAR);
    let key = y.launch(core, Heading::East).unwrap();
    y.fleet.control(
        key,
        Controls {
            throttle: 1.0,
            brake: false,
            manned: true,
            ..Controls::default()
        },
    );
    y.run(0.8);
    let pose_full = y.fleet.pose(key).unwrap();
    let sample_full = y.fleet.frame_sample(key).unwrap();
    let expected_g = pose_full.way_in([0.0, -10.0, 0.0]);
    for i in 0..3 {
        assert!(
            (sample_full.gravity_local[i] - expected_g[i]).abs() < 1e-4,
            "axis {i}: {sample_full:?} vs {expected_g:?}"
        );
    }
    assert!(
        sample_full.origin_accel_local.iter().any(|v| v.abs() > 0.1),
        "加速中载具物理步采样应有非零加速度：{sample_full:?}"
    );
    // 在两个物理步之间仅推进渲染混合时刻（10_800 + 5 ms），物理步采样不得变化。
    let mid_ms = y.ms + 5;
    y.fleet.step(&y.world, &mut y.spaces, &y.catalog, mid_ms);
    let sample_mid = y.fleet.frame_sample(key).unwrap();
    assert_eq!(sample_full, sample_mid, "渲染插值不应影响物理步采样");
    // 显式重置采样锚点后，重新读取加速度应为零。
    y.fleet.reset_motion_anchor(key);
    let reset = y.fleet.frame_sample(key).unwrap();
    assert_eq!(reset.origin_accel_local, [0.0; 3]);
    assert_eq!(reset.spin_accel_local, [0.0; 3]);
}

#[test]
fn frame_sample_gravity_matches_heading_rotation() {
    for heading in [Heading::North, Heading::East, Heading::South, Heading::West] {
        let mut y = Yard::new();
        let g = UniformGravity::with_accel([2.0, -10.0, 0.0]).unwrap();
        y.fleet.set_gravity_field(g);
        let core = y.car(CAR);
        let key = y.launch(core, heading).unwrap();
        y.run(0.05);
        let pose = y.fleet.pose(key).unwrap();
        let sample = y.fleet.frame_sample(key).unwrap();
        let expected = pose.way_in([2.0, -10.0, 0.0]);
        for i in 0..3 {
            assert!(
                (sample.gravity_local[i] - expected[i]).abs() < 1e-4,
                "{heading:?} axis {i}: {:?} vs {expected:?}",
                sample.gravity_local
            );
        }
    }
}
