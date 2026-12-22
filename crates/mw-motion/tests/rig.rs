//! 空间挂接、坐标互换和速度。
use mw_motion::{Act, Drive, Pose, Quat, Rig, RigError, Seat, SpaceId, Time};
use std::f64::consts::{FRAC_PI_2, TAU};

const RING_RADIUS: f64 = 76.394;

fn seat(at: [f64; 3], turn: Quat) -> Seat {
    Seat { at, turn }
}

fn gap(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}

/// 整座一边平移一边让大环转，大环里再斜挂一圈。
fn fortress() -> (Rig, [SpaceId; 3]) {
    let mut rig = Rig::new();
    let drift = Drive::resting(0.0).retarget(2_000, 6.0, 5_000);
    let hull = rig
        .add(
            None,
            seat([4.0, 70.0, -9.0], Quat::about([0.0, 1.0, 0.0], 0.4)),
            Act::Slide([1.0, 0.5, 0.0]),
            drift,
        )
        .unwrap();
    let ring = rig
        .add(
            Some(hull),
            seat([0.0, 112.0, 0.0], Quat::IDENTITY),
            Act::Spin([0.0, 0.0, 2.0]),
            Drive::steady(0, 0.0, 1.0 / 120.0),
        )
        .unwrap();
    let tilted = rig
        .add(
            Some(ring),
            seat([1.0, 2.0, 3.0], Quat::about([1.0, 0.0, 0.0], 0.5)),
            Act::Spin([0.0, 1.0, 0.0]),
            Drive::steady(0, 0.1, -1.0 / 24.0),
        )
        .unwrap();
    (rig, [hull, ring, tilted])
}

/// 手算：绕 z 轴转四分之一圈，最右端到了最高处；中线速度是 2π×76.394÷120 ≈ 4.0 格每秒。
#[test]
fn quarter_turn_lifts_the_right_end_to_the_top() {
    let mut rig = Rig::new();
    let ring = rig
        .add(
            None,
            seat([0.0, 112.0, 0.0], Quat::IDENTITY),
            Act::Spin([0.0, 0.0, 1.0]),
            Drive::steady(0, 0.0, 1.0 / 120.0),
        )
        .unwrap();
    let pose = rig.pose(ring, Time::from_ms(30_000)).unwrap();
    let top = pose.point_out([RING_RADIUS, 0.0, 0.0]);
    assert!(gap(top, [0.0, 112.0 + RING_RADIUS, 0.0]) < 1e-9);
    let v = pose.surface_velocity(top);
    assert!(gap(v, [-4.0, 0.0, 0.0]) < 1e-3, "{v:?}");
}

#[test]
fn inside_and_outside_convert_back() {
    let (rig, ids) = fortress();
    for id in ids {
        for ms in (0..200_000).step_by(3_331) {
            let pose = rig.pose(id, Time::from_ms(ms)).unwrap();
            let p = [12.5, -3.25, 60.0];
            assert!(gap(pose.point_in(pose.point_out(p)), p) < 1e-10);
            assert!(gap(pose.way_in(pose.way_out(p)), p) < 1e-10);
        }
    }
}

/// 速度对照位置的数值导数，不与公式自证。
#[test]
fn surface_velocity_matches_how_points_really_move() {
    let (rig, ids) = fortress();
    for id in ids {
        for ms in (1..20_000).step_by(431) {
            let place = |ms| {
                rig.pose(id, Time::from_ms(ms))
                    .unwrap()
                    .point_out([30.0, 5.0, -8.0])
            };
            let (a, b) = (place(ms - 1), place(ms + 1));
            let real = [0, 1, 2].map(|i| (b[i] - a[i]) / 0.002);
            let told = rig
                .pose(id, Time::from_ms(ms))
                .unwrap()
                .surface_velocity(place(ms));
            assert!(gap(real, told) < 1e-4, "{ms}: {real:?} {told:?}");
        }
    }
}

/// 跑一千小时后，与重新从整圈起算的结果一致。
#[test]
fn a_thousand_hours_later_the_angle_is_still_exact() {
    let mut rig = Rig::new();
    let spin = |start| Drive::steady(start, 0.0, 1.0 / 120.0);
    let at = seat([0.0; 3], Quat::IDENTITY);
    let old = rig
        .add(None, at, Act::Spin([0.0, 0.0, 1.0]), spin(0))
        .unwrap();
    // 三万圈整
    let turns = 3_600_000_000;
    let fresh = rig
        .add(None, at, Act::Spin([0.0, 0.0, 1.0]), spin(turns))
        .unwrap();
    for k in 0..500 {
        let now = Time {
            ms: turns + k * 241,
            part: 0.37,
        };
        let [a, b] = [old, fresh].map(|id| {
            rig.pose(id, now)
                .unwrap()
                .point_out([RING_RADIUS, 0.0, 0.0])
        });
        assert!(gap(a, b) < 1e-6);
    }
}

#[test]
fn parts_of_a_millisecond_count() {
    let (rig, [_, ring, _]) = fortress();
    let place = |part| {
        rig.pose(ring, Time { ms: 9_000, part })
            .unwrap()
            .point_out([RING_RADIUS, 0.0, 0.0])
    };
    let moved = gap(place(0.0), place(0.5));
    assert!(moved > 1e-4 && moved < 1e-2, "{moved}");
}

#[test]
fn seat_orientation_tilts_the_axis() {
    let mut rig = Rig::new();
    let turn = Quat::about([1.0, 0.0, 0.0], FRAC_PI_2);
    let id = rig
        .add(
            None,
            seat([0.0; 3], turn),
            Act::Spin([0.0, 1.0, 0.0]),
            Drive::steady(0, 0.0, 0.5),
        )
        .unwrap();
    // 局部的上方向倒向 +z，角速度也跟着倒。
    let spin = rig.pose(id, Time::from_ms(777)).unwrap().spin;
    assert!(gap(spin, [0.0, 0.0, 0.5 * TAU]) < 1e-9);
}

#[test]
fn bad_spaces_are_refused() {
    let mut rig = Rig::new();
    let (still, flat) = (Drive::resting(0.0), seat([0.0; 3], Quat::IDENTITY));
    assert_eq!(
        rig.add(None, flat, Act::Spin([0.0; 3]), still),
        Err(RigError::BadShape)
    );
    assert_eq!(
        rig.add(
            None,
            seat([f64::NAN; 3], Quat::IDENTITY),
            Act::Slide([1.0, 0.0, 0.0]),
            still
        ),
        Err(RigError::BadShape)
    );
    let (_, [_, _, foreign]) = fortress();
    assert_eq!(
        rig.add(Some(foreign), flat, Act::Spin([0.0, 1.0, 0.0]), still),
        Err(RigError::NoParent)
    );
    assert!(rig.pose(foreign, Time::default()).is_none() && !rig.set_drive(foreign, still));
}

#[test]
fn a_resting_pose_changes_nothing() {
    let p = [1.0, 2.0, 3.0];
    assert_eq!(Pose::REST.point_out(p), p);
    assert_eq!(Pose::REST.surface_velocity(p), [0.0; 3]);
}
