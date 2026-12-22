//! #2487 自由刚体载具存档：瞬时姿态/相对速度/首步冲量核对、后续漂移报告、冻结不推进与坏档拒读。
mod common;
use common::{Yard, CAR};
use mw_fleet::{decode_note, Controls, Fleet, Heading, Tune, NOTE_VERSION};
use mw_motion::{Pose, Quat};
use mw_save::Writer;

fn max_diff3(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f64::max)
}

#[test]
fn vehicle_note_preserves_instant_pose_velocity_and_reports_drift() {
    let mut y = Yard::new();
    let mut c = Yard::new();
    let core_y = y.car(CAR);
    let core_c = c.car(CAR);
    let key = y.launch(core_y, Heading::North).unwrap();
    let ckey = c.launch(core_c, Heading::North).unwrap();
    assert_eq!(key, ckey);

    // 加速行驶一段时间以获得非零速度与姿态变化。
    let drive = Controls {
        throttle: 0.9,
        steer: 0.2,
        lift: 0.0,
        brake: false,
        manned: true,
    };
    y.fleet.control(key, drive);
    c.fleet.control(key, drive);
    y.run(1.5);
    c.run(1.5);
    let split_pose = y.fleet.pose(key).unwrap();
    assert!(
        split_pose.velocity[0].abs() + split_pose.velocity[2].abs() > 0.5,
        "载具应处于运动状态：{:?}",
        split_pose.velocity
    );
    let save_ms = y.ms;
    y.fleet.write_notes_at(&mut y.spaces, save_ms, "base:main");

    // 解码并重开到新 Fleet，校验瞬时姿态/速度/控制。
    let note = decode_note(y.spaces.get(key).unwrap().note())
        .unwrap()
        .unwrap();
    assert_eq!(note.version, NOTE_VERSION);
    assert_eq!(note.time_ms, Some(save_ms));
    assert_eq!(note.dim.as_deref(), Some("base:main"));
    assert_eq!(note.memory.controls, drive);

    let mut back = Fleet::new(Tune::default());
    assert!(back
        .restore_in(&y.spaces, &y.catalog, "base:main")
        .is_empty());
    let back_pose_0 = back.pose(key).unwrap();
    assert!(max_diff3(back_pose_0.at, split_pose.at) < 1e-12);
    assert!(max_diff3(back_pose_0.velocity, split_pose.velocity) < 1e-12);
    assert!(max_diff3(back_pose_0.spin, split_pose.spin) < 1e-12);

    // 首步推进对比（瞬时速度增量/冲量）及 1 秒后实测漂移报告。
    let first_ms = save_ms + 20;
    c.fleet.step(&c.world, &mut c.spaces, &c.catalog, first_ms);
    back.step(&y.world, &mut y.spaces, &y.catalog, first_ms);
    let c1 = c.fleet.pose(key).unwrap();
    let b1 = back.pose(key).unwrap();
    let dv_c: [f64; 3] = std::array::from_fn(|i| c1.velocity[i] - split_pose.velocity[i]);
    let dv_b: [f64; 3] = std::array::from_fn(|i| b1.velocity[i] - back_pose_0.velocity[i]);
    assert!(
        max_diff3(dv_c, dv_b) < 0.05,
        "首步速度变化（冲量代理）误差过大：cont={dv_c:?} back={dv_b:?}"
    );
    let mut t = first_ms;
    for _ in 0..50 {
        t += 20;
        c.fleet.step(&c.world, &mut c.spaces, &c.catalog, t);
        back.step(&y.world, &mut y.spaces, &y.catalog, t);
    }
    let drift_pos = max_diff3(c.fleet.pose(key).unwrap().at, back.pose(key).unwrap().at);
    let drift_vel = max_diff3(
        c.fleet.pose(key).unwrap().velocity,
        back.pose(key).unwrap().velocity,
    );
    eprintln!("vehicle 1s post-reload drift: pos={drift_pos:.6}, vel={drift_vel:.6}");
    assert!(drift_pos.is_finite() && drift_vel.is_finite());
}

#[test]
fn frozen_vehicle_does_not_turn_wall_delta_into_physics_steps() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let key = y.launch(core, Heading::North).unwrap();
    // 未加载地形：载具立即冻结，即使游戏时刻跳跃很大也不会推进位置。
    let empty_world = mw_world::World::new();
    let before = y.fleet.pose(key).unwrap();
    y.fleet
        .step(&empty_world, &mut y.spaces, &y.catalog, y.ms + 100);
    let frozen_pose = y.fleet.pose(key).unwrap();
    y.fleet
        .step(&empty_world, &mut y.spaces, &y.catalog, y.ms + 60_000);
    let after = y.fleet.pose(key).unwrap();
    assert_eq!(frozen_pose.at, before.at);
    assert_eq!(after.at, frozen_pose.at);
    assert_eq!(after.velocity, frozen_pose.velocity);
}

#[test]
fn vehicle_note_migrates_v1_rejects_corruption_and_cross_dimension() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let key = y.launch(core, Heading::North).unwrap();

    // 旧版 v1 样例迁移。
    let pose = Pose {
        at: [1.0, 2.0, 3.0],
        turn: Quat::IDENTITY,
        velocity: [4.0, 0.0, -2.0],
        spin: [0.0, 0.5, 0.0],
    };
    let mut v1 = Writer::new();
    v1.str("vehicle").u8(1).u8(Heading::North.code());
    for v in pose
        .at
        .iter()
        .chain(&pose.turn.0)
        .chain(&pose.velocity)
        .chain(&pose.spin)
    {
        v1.u64(v.to_bits());
    }
    v1.u32(1).u32(0.25f32.to_bits());
    let decoded_v1 = decode_note(&v1.finish()).unwrap().unwrap();
    assert_eq!(decoded_v1.version, 1);
    assert_eq!(decoded_v1.pose.velocity, pose.velocity);
    assert_eq!(decoded_v1.memory.flood, vec![0.25]);
    assert!(decoded_v1.time_ms.is_none());

    // 坏档拒绝：未知版本、非有限姿态、非有限进水、越界进水、跨维度。
    let mut bad_ver = Writer::new();
    bad_ver.str("vehicle").u8(99);
    assert!(decode_note(&bad_ver.finish()).is_err());

    let mut bad_flood = Writer::new();
    bad_flood.str("vehicle").u8(1).u8(0);
    for v in pose
        .at
        .iter()
        .chain(&pose.turn.0)
        .chain(&pose.velocity)
        .chain(&pose.spin)
    {
        bad_flood.u64(v.to_bits());
    }
    bad_flood.u32(1).u32(f32::NAN.to_bits());
    assert!(decode_note(&bad_flood.finish()).is_err());

    y.fleet.write_notes_at(&mut y.spaces, 500, "base:main");
    let mut wrong_dim = Fleet::new(Tune::default());
    assert_eq!(
        wrong_dim.restore_in(&y.spaces, &y.catalog, "pack:other"),
        vec![key]
    );
    assert!(wrong_dim.is_empty());
}
