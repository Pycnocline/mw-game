//! 确认、重走和装不下时怎么办。
use super::*;

fn at(x: f32) -> PlayerPose {
    PlayerPose {
        feet: [x, 64., 0.],
        ..Default::default()
    }
}

/// 每 20 毫秒往前走一格的四分之一，走 `n` 步。
fn walked(n: u32) -> (Trail, Instant) {
    let start = Instant::now();
    let mut trail = Trail::default();
    trail.clear();
    for i in 0..n {
        assert!(trail.record(at(i as f32 * 0.25), start + Duration::from_millis(20) * i));
    }
    (trail, start + Duration::from_millis(20) * n)
}

fn sent(trail: &Trail) -> Vec<(u64, f32)> {
    let steps = trail.unconfirmed(0, false).steps;
    steps.iter().map(|s| (s.sequence, s.pose.feet[0])).collect()
}

#[test]
fn everything_unconfirmed_is_sent_again_until_the_server_settles_it() {
    let (mut trail, now) = walked(4);
    assert_eq!(sent(&trail), [(1, 0.), (2, 0.25), (3, 0.5), (4, 0.75)]);
    assert_eq!(trail.hear((2, 0), at(0.25), now), None);
    assert_eq!(sent(&trail), [(3, 0.5), (4, 0.75)]);
    // 迟到的旧回复不会把确认点拉回去。
    assert_eq!(trail.hear((1, 0), at(0.), now), None);
    assert_eq!(sent(&trail), [(3, 0.5), (4, 0.75)]);
    assert_eq!(trail.hear((4, 0), at(0.75), now), None);
    assert_eq!(sent(&trail), [(4, 0.75)], "站着也要续租约");
    assert!(!trail.record(at(0.75), now), "没动不记");
}

#[test]
fn a_correction_replays_what_was_walked_after_the_settled_step() {
    let (mut trail, now) = walked(4);
    let told = trail.hear((2, 1), at(0.25), now).unwrap();
    assert_eq!(told.pose, at(0.25));
    assert_eq!(told.after, [[0.25, 0., 0.], [0.25, 0., 0.]]);
    // 重走时第二步撞上了墙。
    trail.retrace(&[[0.5, 64., 0.], [0.5, 64., 0.]]);
    assert_eq!(sent(&trail), [(5, 0.25), (6, 0.5), (7, 0.5)]);
    // 改之前发出的那些，回复里还是旧校正号，不再理会。
    assert_eq!(trail.hear((2, 0), at(0.25), now), None);
    assert_eq!(trail.hear((2, 1), at(0.25), now), None, "同一次只改一回");
    // 马上又被改：不再重走。
    let told = trail.hear((5, 2), at(0.25), now).unwrap();
    assert!(told.after.is_empty());
    assert_eq!(sent(&trail), [(8, 0.25)]);
}

#[test]
fn a_teleport_stops_where_the_server_says() {
    let (mut trail, now) = walked(4);
    let told = trail.hear((2, 1), at(90.), now).unwrap();
    assert_eq!((told.pose, told.after.len()), (at(90.), 0));
    // 已按入场换到新位置再走的，只换校正号，不打断。
    let (mut trail, now) = walked(4);
    trail.clear();
    trail.record(at(90.), now);
    trail.record(at(90.5), now + STEP);
    assert_eq!(trail.hear((2, 1), at(90.), now), None);
    assert_eq!(sent(&trail), [(5, 90.), (6, 90.5)]);
    assert_eq!(trail.unconfirmed(0, false).turn, 1);
    // 等方块时听到的校正号也算数，不必再等一次回复。
    trail.clear();
    assert_eq!(trail.hear((6, 2), at(120.), now), None);
    trail.record(at(120.), now);
    assert_eq!(trail.unconfirmed(0, false).turn, 2);
}

#[test]
fn move_meta_derives_mode_velocity_and_single_move() {
    let start = Instant::now();
    let mut trail = Trail::default();
    trail.clear();
    assert!(trail.record(at(0.0), start));
    let u1 = trail.unconfirmed(7, false);
    assert!(u1.single_move(9).is_some());
    let stamp = FrameStamp::new("base:overworld", None, 1200, 3);
    let m1 = u1.move_meta(&stamp);
    assert_eq!(m1.stamp, stamp);
    assert_eq!(m1.motion.mode, MotionMode::Passive);
    assert_eq!(m1.motion.rel_vel, [0.0; 3]);

    assert!(trail.record(at(0.5), start + Duration::from_millis(100)));
    let u2 = trail.unconfirmed(7, false);
    assert!(u2.single_move(9).is_none());
    let m2 = u2.move_meta(&stamp);
    assert_eq!(m2.motion.mode, MotionMode::Active);
    assert!((m2.motion.rel_vel[0] - 5.0).abs() < 1e-3);

    let explicit = MotionState {
        mode: MotionMode::FreeFloat,
        rel_vel: [1.0, 2.0, 3.0],
        constraint_active: false,
    };
    assert!(trail.record_with_motion(at(0.6), Some(explicit), start + Duration::from_millis(150)));
    let u3 = trail.unconfirmed(7, false);
    assert_eq!(u3.move_meta(&stamp).motion, explicit);
}

#[test]
fn a_long_silence_keeps_the_corners() {
    let start = Instant::now();
    let mut trail = Trail::default();
    let corner = MAX_PATH_STEPS as u32;
    for i in 0..corner * 2 {
        let mut pose = at(i.min(corner) as f32 * 0.1);
        pose.feet[2] = i.saturating_sub(corner) as f32 * 0.1;
        trail.record(pose, start + Duration::from_millis(20) * i);
    }
    let steps = trail.unconfirmed(0, false).steps;
    assert_eq!(steps.len(), MAX_PATH_STEPS);
    assert!(steps.iter().any(|s| s.pose.feet == [15., 64., 0.]));
    assert_eq!(steps[0].pose, at(0.));
    let path = Unconfirmed {
        steps,
        ..Default::default()
    };
    path.path(3).seal().unwrap();
}
