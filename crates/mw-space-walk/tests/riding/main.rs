//! 上下大环和载具、被推开、斜坡下滑。
mod scene;

use glam::{IVec3, Vec3};
use mw_motion::{Pose, Quat};
use mw_player::{MoveInput, VoxelView};
use mw_space_walk::Nearby;
use scene::{Scene, DT, RING};
use std::f64::consts::TAU;

fn gap(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}

fn forward() -> MoveInput {
    MoveInput {
        forward: 1.0,
        ..MoveInput::default()
    }
}

/// 圆心离地 120 格、120 秒转一圈的大环。
fn turning(t: f64) -> Pose {
    let spin = TAU / 120.0;
    Pose {
        at: [0.0, 120.0, 0.0],
        turn: Quat::about([0.0, 0.0, 1.0], spin * t),
        velocity: [0.0; 3],
        spin: [0.0, 0.0, spin],
    }
}

/// 真空纯旋转大环：进入舱内不自动吸上顶板；共转站立在内甲板后可随环转动并走满一圈。
#[test]
fn falling_onto_the_top_of_a_turning_ring_and_walking_a_lap() {
    // 顶部内甲板的地面高 120 + 70.4，人先在它下面 6 格处，不共转且未触地时不得自动授予站立。
    let mut s = Scene::ring(turning, Vec3::new(0.5, 184.0, 0.5));
    let out = s.frame(MoveInput::default());
    assert!(out.switched && s.rider.current() == Some(s.key));
    assert!(s.rider.contact().in_volume && !s.rider.contact().feet_touching);
    assert_eq!(s.rider.contact().normal_load_per_mass, 0.0);
    assert!(!s.player.body.on_ground);

    // 共转站在内甲板（周期 30 s 对应真实离心载荷 ≈ 3.088 格/秒²），跟着环转再走满一圈。
    let spin = TAU / 30.0;
    let ring_30 = move |t: f64| Pose {
        at: [0.0, 120.0, 0.0],
        turn: Quat::about([0.0, 0.0, 1.0], spin * t),
        velocity: [0.0; 3],
        spin: [0.0, 0.0, spin],
    };
    let mut s = Scene::ring(ring_30, Vec3::ZERO);
    let placed = s.placed();
    s.rider = mw_space_walk::Rider::inside(s.key, placed);
    s.player.teleport(Vec3::new(10.5, 0.0, 10.5));
    let step = |s: &mut Scene, movement: MoveInput| {
        let p = s.placed();
        let near = Nearby {
            key: s.key,
            space: s.spaces.get(s.key).unwrap(),
            placed: p,
            hold: RING,
            priority: 0,
        };
        let sample = near.frame_sample((s.time * 1000.0) as u64, [0.0; 3], [0.0; 3]);
        s.rider
            .step_ring_physics(&mut s.player, &near, &sample, &movement, &s.reg, DT);
        s.rider.update(&mut s.player, &[near], &s.land, &s.reg, DT);
        s.time += f64::from(DT);
    };
    for _ in 0..30 {
        step(&mut s, MoveInput::default());
    }
    assert!(s.player.body.on_ground);
    assert!(s.rider.contact().normal_load_per_mass > 3.0);

    // 站着不动，格子坐标不变，外层位置跟着环转。
    let (still, start) = (s.player.body.pos, s.eye());
    for _ in 0..150 {
        step(&mut s, MoveInput::default());
    }
    assert!(s.player.body.pos.distance(still) < 1e-3);
    assert!(gap(s.eye(), start) > 20.0);

    // 走满一圈，坐标收回到一圈以内。
    s.player.look.yaw = std::f32::consts::FRAC_PI_2;
    s.player.look.pitch = 0.0;
    let seconds = TAU as f32 * 70.394 / s.player.cfg.walk_speed;
    for _ in 0..((seconds + 2.0) / DT) as usize {
        step(&mut s, forward());
        assert!((0.0..480.0).contains(&s.player.body.pos.x));
        assert!(s.player.body.on_ground);
    }
    assert!(s.player.body.pos.x != still.x);
}

fn drive(t: f64) -> Pose {
    Pose {
        at: [6.0 * t, 1.0, 0.0],
        velocity: [6.0, 0.0, 0.0],
        ..Pose::REST
    }
}

#[test]
fn landing_on_a_moving_car_riding_jumping_and_leaving() {
    let mut s = Scene::car(drive, Vec3::new(3.0, 8.0, 0.5));
    for _ in 0..90 {
        s.frame(MoveInput::default());
    }
    assert_eq!(s.rider.current(), Some(s.key));
    assert!(s.player.body.on_ground && (s.player.body.pos.y - 1.0).abs() < 0.01);
    let ground_speed = |s: &mut Scene, input: MoveInput| {
        let a = s.rider.outer_feet(&s.player);
        for _ in 0..30 {
            s.frame(input);
        }
        (s.rider.outer_feet(&s.player)[0] - a[0]) / 0.5
    };
    assert!((ground_speed(&mut s, MoveInput::default()) - 6.0).abs() < 0.05);
    let jump = MoveInput {
        jump: true,
        ..MoveInput::default()
    };
    for _ in 0..60 {
        assert!(!s.frame(jump).switched, "车上起跳不下车");
    }
    // 朝 -z 走下车：回到主世界，带着车速落地。
    let mut left = false;
    for _ in 0..240 {
        if s.frame(forward()).switched {
            left = true;
            assert!(
                (s.player.body.vel.x - 6.0).abs() < 0.5,
                "{:?}",
                s.player.body.vel
            );
            break;
        }
    }
    assert!(left && s.rider.current().is_none());
    for _ in 0..60 {
        s.frame(MoveInput::default());
    }
    assert!(s.player.body.on_ground && s.player.body.pos.y.abs() < 0.01);
}

/// 车头的墙撞上站着的人：人被推着走，不进墙；背后有墙时报告夹住。
#[test]
fn a_moving_wall_pushes_people_and_reports_crushing() {
    let mut s = Scene::car(drive, Vec3::new(9.0, 0.0, 0.5));
    for z in -5..=5 {
        for y in -1..3 {
            s.put(5, y, z);
        }
    }
    for _ in 0..60 {
        assert!(!s.frame(MoveInput::default()).crushed);
        let front = s.placed().pose.at[0] + 6.0;
        let feet = f64::from(s.player.body.pos.x);
        assert!(feet - 0.3 > front - 0.1, "人在墙里：{feet} 与 {front}");
    }
    assert!(s.rider.current().is_none(), "站在地上不会被车带走");
    let wall = s.player.body.pos.x.ceil() as i32 + 3;
    for y in 0..4 {
        for z in -3..4 {
            s.land.block(wall, y, z);
        }
    }
    let crushed = (0..60).any(|_| s.frame(MoveInput::default()).crushed);
    assert!(crushed);
    assert!(
        s.player.body.pos.x + 0.3 <= wall as f32 + 0.01,
        "不能被推进墙里"
    );
}

fn tilted(degrees: f64) -> impl Fn(f64) -> Pose {
    move |_| Pose {
        at: [0.0, 20.0, 0.0],
        turn: Quat::about([0.0, 0.0, 1.0], degrees.to_radians()),
        ..Pose::REST
    }
}

#[test]
fn steep_decks_slide_and_gentle_ones_hold() {
    // 库仑摩擦在 20° 坡上的净减速度为 g*(μk*cos20° - sin20°) ≈ 11.61，
    // 比旧路径忽略下滑分量的 24.0 更慢，因此先等落地滑行刹停再核对静摩擦锁住。
    for (degrees, slides, settle) in [(20.0, false, 60), (45.0, true, 45)] {
        let mut s = Scene::car(tilted(degrees), Vec3::new(0.0, 24.0, 0.0));
        for _ in 0..settle {
            s.frame(MoveInput::default());
        }
        assert_eq!(s.rider.current(), Some(s.key), "{degrees} 度");
        let start = s.player.body.pos;
        for _ in 0..20 {
            s.frame(MoveInput::default());
        }
        let moved = start.x - s.player.body.pos.x;
        assert_eq!(moved > 0.3, slides, "{degrees} 度滑了 {moved}");
        assert!(slides || moved.abs() < 1e-3, "{degrees} 度滑了 {moved}");
    }
}

#[test]
fn a_vanished_space_returns_people_outside() {
    let mut s = Scene::car(drive, Vec3::new(3.0, 4.0, 0.5));
    for _ in 0..60 {
        s.frame(MoveInput::default());
    }
    let feet = s.rider.outer_feet(&s.player);
    let out = s.rider.update(&mut s.player, &[], &s.land, &s.reg, DT);
    assert!(out.switched && s.rider.current().is_none());
    assert!(gap(feet, s.rider.outer_feet(&s.player)) < 0.05);
}

/// 边缘和骨架挖不动也盖不了，但能站。
#[test]
fn the_rim_is_a_fixed_walkway() {
    let s = Scene::ring(turning, Vec3::ZERO);
    let near = Nearby {
        key: s.key,
        space: s.spaces.get(s.key).unwrap(),
        placed: s.placed(),
        hold: RING,
        priority: 0,
    };
    let v = near.view(&s.reg);
    let (deck, rim) = (IVec3::new(4, -1, 5), IVec3::new(4, -1, 30));
    assert!(v.break_seconds(deck).is_some() && v.break_seconds(rim).is_none());
    assert!(v.replaceable(deck + IVec3::Y) && !v.replaceable(rim + IVec3::Y));
    assert!(v.break_seconds(IVec3::new(4, -4, 5)).is_none());
}
