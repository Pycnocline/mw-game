//! 参考系惯性项、旋转圆筒内跳与复合参考系轨迹验收测试（#2481）。
use mw_motion::{Pose, Quat};
use mw_physics::{
    frame_accel, frame_accel_general, frame_sample_from_pose, integrate_step_inertial,
    integrate_step_local, FrameSample, InertialState, FIXED_DT,
};

fn max_diff(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0_f64, f64::max)
}

#[test]
fn centrifugal_coriolis_euler_and_free_fall_frame_vectors() {
    let base = FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0; 3],
        origin_accel_local: [0.0; 3],
        spin_local: [0.0, 0.0, 0.2],
        spin_accel_local: [0.0; 3],
    };

    // 离心项：ω=(0,0,0.2), r=(50,0,0) -> (+2,0,0)
    let b = frame_accel_general(&base, [50.0, 0.0, 0.0], [0.0; 3]);
    assert!(max_diff(b.centrifugal, [2.0, 0.0, 0.0]) <= 1e-6);
    assert!(max_diff(b.coriolis, [0.0; 3]) <= 1e-6);
    assert!(max_diff(b.euler, [0.0; 3]) <= 1e-6);

    // 半径减半 -> 1
    let half = frame_accel_general(&base, [25.0, 0.0, 0.0], [0.0; 3]);
    assert!(max_diff(half.centrifugal, [1.0, 0.0, 0.0]) <= 1e-6);

    // 转速翻倍 -> 8
    let dbl = FrameSample {
        spin_local: [0.0, 0.0, 0.4],
        ..base
    };
    let dbl_c = frame_accel_general(&dbl, [50.0, 0.0, 0.0], [0.0; 3]).centrifugal;
    assert!(max_diff(dbl_c, [8.0, 0.0, 0.0]) <= 1e-6);

    // 反转仍为 2
    let rev = FrameSample {
        spin_local: [0.0, 0.0, -0.2],
        ..base
    };
    let rev_c = frame_accel_general(&rev, [50.0, 0.0, 0.0], [0.0; 3]).centrifugal;
    assert!(max_diff(rev_c, [2.0, 0.0, 0.0]) <= 1e-6);

    // 轴上为零；轴向坐标加 30 不改变结果。
    let on_axis = frame_accel_general(&base, [0.0, 0.0, 30.0], [0.0; 3]).centrifugal;
    let shifted = frame_accel_general(&base, [50.0, 0.0, 30.0], [0.0; 3]).centrifugal;
    assert!(max_diff(on_axis, [0.0; 3]) <= 1e-6);
    assert!(max_diff(shifted, [2.0, 0.0, 0.0]) <= 1e-6);

    // 科里奥利项：v_rel=(-2,0,0) -> (0,+0.8,0)，反转 ω 变号。
    let cor = frame_accel_general(&base, [50.0, 0.0, 0.0], [-2.0, 0.0, 0.0]);
    assert!(max_diff(cor.coriolis, [0.0, 0.8, 0.0]) <= 1e-6);
    let cor_rev = frame_accel_general(&rev, [50.0, 0.0, 0.0], [-2.0, 0.0, 0.0]);
    assert!(max_diff(cor_rev.coriolis, [0.0, -0.8, 0.0]) <= 1e-6);

    // 欧拉项：α=(0,0,0.01), r=(50,0,0) -> (0,-0.5,0)
    let eul_sample = FrameSample {
        spin_accel_local: [0.0, 0.0, 0.01],
        ..base
    };
    let eul = frame_accel_general(&eul_sample, [50.0, 0.0, 0.0], [0.0; 3]).euler;
    assert!(max_diff(eul, [0.0, -0.5, 0.0]) <= 1e-6);

    // 无旋转且 a₀ = g 时相对加速度为零。
    let fall = FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0, -20.0, 0.0],
        origin_accel_local: [0.0, -20.0, 0.0],
        spin_local: [0.0; 3],
        spin_accel_local: [0.0; 3],
    };
    let rel = frame_accel(&fall, [1.0, 2.0, 3.0], [-4.0, 5.0, 6.0]);
    assert!(max_diff(rel, [0.0; 3]) <= 1e-6);
}

#[test]
fn rotating_cylinder_inward_jump_matches_outer_straight_line() {
    let omega = 0.2_f64;
    let sample = FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0; 3],
        origin_accel_local: [0.0; 3],
        spin_local: [0.0, 0.0, omega],
        spin_accel_local: [0.0; 3],
    };
    let mut r = [50.0, 0.0, 0.0];
    let mut v = [-2.0, 0.0, 0.0];

    for step in 1..=180_u64 {
        integrate_step_local(&sample, &mut r, &mut v, FIXED_DT);
        if matches!(step, 60 | 120 | 180) {
            let t = step as f64 * FIXED_DT;
            let pose = Pose {
                at: [0.0; 3],
                turn: Quat::about([0.0, 0.0, 1.0], omega * t),
                velocity: [0.0; 3],
                spin: [0.0, 0.0, omega],
            };
            let outer = pose.point_out(r);
            let exact = [50.0 - 2.0 * t, 10.0 * t, 0.0];
            assert!(
                max_diff(outer, exact) <= 0.05,
                "t={t}: outer={outer:?}, exact={exact:?}"
            );
        }
    }
}

#[test]
fn tilted_axis_combined_translation_and_zero_spin() {
    let axis = {
        let raw = [0.3_f64, 0.4, 0.86];
        let n = raw[0].hypot(raw[1]).hypot(raw[2]);
        raw.map(|c| c / n)
    };
    let omega = 0.25_f64;
    let v0_origin = [3.0, -1.0, 2.0];
    let a0_outer = [1.5, 0.5, -0.8];
    let gravity_outer = [0.0, -10.0, 0.0];

    let r0_outer = [12.0, -4.0, 7.0];
    let v0_outer = [4.0, 2.0, -3.0];

    let start_pose = Pose {
        at: [0.0; 3],
        turn: Quat::IDENTITY,
        velocity: v0_origin,
        spin: axis.map(|c| c * omega),
    };
    let surf = start_pose.surface_velocity(r0_outer);
    let mut r_local = start_pose.point_in(r0_outer);
    let mut v_local = start_pose.way_in([
        v0_outer[0] - surf[0],
        v0_outer[1] - surf[1],
        v0_outer[2] - surf[2],
    ]);
    let mut inertial = InertialState {
        pos: r0_outer,
        vel: v0_outer,
    };

    for step in 0..120_u64 {
        let t = step as f64 * FIXED_DT;
        let pose = pose_at(t, axis, omega, v0_origin, a0_outer);
        let s = frame_sample_from_pose(0, &pose, gravity_outer, a0_outer, [0.0; 3]);
        integrate_step_local(&s, &mut r_local, &mut v_local, FIXED_DT);
        integrate_step_inertial(&mut inertial, gravity_outer, FIXED_DT);
    }

    let pose_end = pose_at(120.0 * FIXED_DT, axis, omega, v0_origin, a0_outer);
    assert!(max_diff(pose_end.point_out(r_local), inertial.pos) <= 0.05);

    // 零转速场景：纯平动参考系与通用公式一致。
    let zero_spin = FrameSample {
        time_ms: 0,
        origin: [5.0, 0.0, 0.0],
        gravity_local: [0.0, -10.0, 0.0],
        origin_accel_local: [2.0, 0.0, 0.0],
        spin_local: [0.0; 3],
        spin_accel_local: [0.0; 3],
    };
    let a = frame_accel(&zero_spin, [9.0, 3.0, -2.0], [1.0, 0.0, 0.0]);
    assert!(max_diff(a, [-2.0, -10.0, 0.0]) <= 1e-12);
}

fn pose_at(t: f64, axis: [f64; 3], omega: f64, v0: [f64; 3], a0: [f64; 3]) -> Pose {
    Pose {
        at: [
            v0[0] * t + 0.5 * a0[0] * t * t,
            v0[1] * t + 0.5 * a0[1] * t * t,
            v0[2] * t + 0.5 * a0[2] * t * t,
        ],
        turn: Quat::about(axis, omega * t),
        velocity: [v0[0] + a0[0] * t, v0[1] + a0[1] * t, v0[2] + a0[2] * t],
        spin: axis.map(|c| c * omega),
    }
}
