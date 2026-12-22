//! `Drive`、`Rig`、`FrameAnchor` 与弯曲环面适配器验收测试（#2481）。
use mw_motion::{Act, Drive, Pose, Quat, Rig, Seat, Time};
use mw_physics::{
    drive_deriv, drive_spin_vectors, enter_frame, frame_accel, frame_sample_for_placed,
    frame_sample_from_rig, leave_frame, restore_ring_state, sample_from_adjacent_poses,
    step_in_placed_frame, FrameAnchor, FrameSample, FIXED_DT,
};
use mw_ring::RingShape;
use mw_space::{Grid, Mover, Placed};
use std::f64::consts::TAU;

fn max_diff(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0_f64, f64::max)
}

#[test]
fn drive_ramp_endpoints_rev_to_rad_and_rig_adapter() {
    let d = Drive::steady(0, 0.0, 0.0).retarget(1000, 0.5, 2000);
    // 变速两端加速度严格为零。
    assert_eq!(drive_deriv(&d, Time::from_ms(1000)).2, 0.0);
    assert_eq!(drive_deriv(&d, Time::from_ms(3000)).2, 0.0);
    assert_eq!(drive_deriv(&d, Time::from_ms(500)).2, 0.0);
    assert_eq!(drive_deriv(&d, Time::from_ms(4000)).2, 0.0);

    // 中段解析加速度与中心差分一致。
    let (_, _, accel) = drive_deriv(&d, Time::from_ms(2000));
    let (_, r_lo) = d.at(Time::from_ms(1999));
    let (_, r_hi) = d.at(Time::from_ms(2001));
    let num = (r_hi - r_lo) / 0.002;
    assert!((accel - num).abs() <= 1e-5, "accel={accel}, num={num}");

    let (omega, alpha) = drive_spin_vectors(&d, [0.0, 0.0, 1.0], Time::from_ms(2000));
    let (_, rev_s, rev_s2) = drive_deriv(&d, Time::from_ms(2000));
    assert!((omega[2] - rev_s * TAU).abs() <= 1e-12);
    assert!((alpha[2] - rev_s2 * TAU).abs() <= 1e-12);

    // Rig 适配器：倾斜转轴下的角速度与角加速度正确转到随体轴。
    let mut rig = Rig::new();
    let id = rig
        .add(
            None,
            Seat {
                at: [0.0; 3],
                turn: Quat::about([1.0, 0.0, 0.0], 0.4),
            },
            Act::Spin([0.0, 0.0, 1.0]),
            d,
        )
        .expect("valid rig");
    let s = frame_sample_from_rig(
        &rig,
        id,
        Act::Spin([0.0, 0.0, 1.0]),
        Time::from_ms(2000),
        [0.0; 3],
    )
    .expect("rig sample");
    assert!((s.spin_local[2] - rev_s * TAU).abs() <= 1e-9);
    assert!((s.spin_accel_local[2] - rev_s2 * TAU).abs() <= 1e-9);
    assert!(max_diff([s.spin_local[0], s.spin_local[1], 0.0], [0.0; 3]) <= 1e-9);
}

#[test]
fn frame_anchor_zero_impulse_on_first_teleport_freeze_unfreeze() {
    let mut anchor = FrameAnchor::new();
    let g = [0.0, -20.0, 0.0];
    let p0 = Pose {
        at: [100.0, 0.0, 0.0],
        turn: Quat::IDENTITY,
        velocity: [50.0, 0.0, 0.0],
        spin: [0.0, 0.0, 1.0],
    };
    // 首次采样无虚假加速度。
    let s0 = anchor.sample(100, p0, g).expect("first sample");
    assert_eq!(s0.origin_accel_local, [0.0; 3]);
    assert_eq!(s0.spin_accel_local, [0.0; 3]);

    // 正常相邻物理步产生加速度。
    let p1 = Pose {
        at: [105.0, 0.0, 0.0],
        turn: Quat::IDENTITY,
        velocity: [60.0, 0.0, 0.0],
        spin: [0.0, 0.0, 1.5],
    };
    let s1 = anchor.sample(200, p1, g).expect("adjacent sample");
    assert!((s1.origin_accel_local[0] - 100.0).abs() <= 1e-9);
    assert!((s1.spin_accel_local[2] - 5.0).abs() <= 1e-9);

    // 传送或冻结/解冻后重置，不与旧姿态差分。
    anchor.reset();
    let p_tp = Pose {
        at: [-500.0, 20.0, 0.0],
        turn: Quat::IDENTITY,
        velocity: [0.0; 3],
        spin: [0.0; 3],
    };
    let s_tp = anchor.sample(5000, p_tp, g).expect("post-reset sample");
    assert_eq!(s_tp.origin_accel_local, [0.0; 3]);
    assert_eq!(s_tp.spin_accel_local, [0.0; 3]);

    assert!(sample_from_adjacent_poses(&p0, 200, &p1, 200, g).is_err());
    assert!(anchor.sample(4000, p_tp, g).is_err());
}

#[test]
fn ring_physical_radius_and_reversible_enter_leave() {
    let ring = RingShape::standard();
    let r_in = ring.radius() - ring.rim();
    assert!((r_in - 70.3943728).abs() <= 1e-5);

    // RingPlan 周期数值对照：T=120s -> ~0.193, T=60s -> ~0.772, 静止 -> 0
    for (period, expected) in [(120.0_f64, 0.192990), (60.0, 0.771961)] {
        let omega = TAU / period;
        let s = FrameSample {
            time_ms: 0,
            origin: [0.0; 3],
            gravity_local: [0.0; 3],
            origin_accel_local: [0.0; 3],
            spin_local: [0.0, 0.0, omega],
            spin_accel_local: [0.0; 3],
        };
        let a = frame_accel(&s, [0.0, -r_in, 0.0], [0.0; 3]);
        assert!((a[1] - (-expected)).abs() <= 1e-4, "T={period}: a={a:?}");
    }

    let mover = Mover {
        at: [120.0, 0.0, 12.0],
        velocity: [3.0, -1.0, 0.5],
    };
    let phys = restore_ring_state(&Grid::Ring(ring), mover);
    let radial = phys.pos_local[0].hypot(phys.pos_local[1]);
    assert!((radial - r_in).abs() <= 1e-9);

    let placed = Placed {
        grid: Grid::Ring(ring),
        pose: Pose {
            at: [10.0, -5.0, 2.0],
            turn: Quat::about([0.0, 0.0, 1.0], 0.7),
            velocity: [4.0, -2.0, 1.0],
            spin: [0.0, 0.0, 0.15],
        },
    };
    let outer_in = leave_frame(&placed, mover);
    let roundtrip = enter_frame(&placed, outer_in);
    assert!(max_diff(roundtrip.at, mover.at) <= 1e-6);
    assert!(max_diff(roundtrip.velocity, mover.velocity) <= 1e-6);

    let mut stepped = mover;
    let s = frame_sample_for_placed(0, &placed, [0.0; 3], [0.0; 3], [0.0; 3]);
    step_in_placed_frame(&placed, &s, &mut stepped, FIXED_DT);
    assert!(stepped.at[1] < mover.at[1]);
}
