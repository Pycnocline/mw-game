//! 分介质游泳、俯仰三维下潜、潜行加速下沉、入水缓冲与浅水行走测试。

use glam::{Vec2, Vec3};
use mw_player::testing::GridView;
use mw_player::CellVec;
use mw_player::{FrameInput, MoveInput, Player, PlayerConfig};

const DT: f32 = 1.0 / 120.0;

fn deep_water() -> GridView {
    let mut w = GridView {
        floor_y: -30,
        ..GridView::flat()
    };
    w.water_box(CellVec::new(-12, -30, -20), CellVec::new(12, 0, 12));
    w
}

fn deep_lava() -> GridView {
    let mut w = GridView {
        floor_y: -30,
        ..GridView::flat()
    };
    w.lava_box(CellVec::new(-12, -30, -20), CellVec::new(12, 0, 12));
    w
}

#[test]
fn lava_moves_and_rises_slower_than_water_and_blocks_sprint() {
    let c = PlayerConfig::default();
    let (water, lava) = (deep_water(), deep_lava());

    let mut bw = mw_player::Body::new(Vec3::new(0.5, -10.0, 0.5), &c);
    let mut bl = mw_player::Body::new(Vec3::new(0.5, -10.0, 0.5), &c);
    let sprint_fwd = MoveInput {
        forward: 1.0,
        sprint: true,
        ..Default::default()
    };
    for _ in 0..240 {
        bw.step(&water, &c, 0.0, &sprint_fwd, DT);
        bl.step(&lava, &c, 0.0, &sprint_fwd, DT);
    }
    assert!(bw.in_liquid && !bw.in_lava);
    assert!(bl.in_liquid && bl.in_lava && bl.head_in_lava);
    assert!(!bl.sprinting, "熔岩中禁止疾跑");
    assert!((bl.vel.z.abs() - c.lava.speed).abs() < 0.03);
    assert!(bl.vel.z.abs() < bw.vel.z.abs() * 0.5);

    let up = MoveInput {
        jump: true,
        ..Default::default()
    };
    for _ in 0..180 {
        bw.step(&water, &c, 0.0, &up, DT);
        bl.step(&lava, &c, 0.0, &up, DT);
    }
    assert!((bw.vel.y - c.swim_up_speed).abs() < 0.05);
    assert!((bl.vel.y - c.lava.up_speed).abs() < 0.05);
    assert!(bl.vel.y < bw.vel.y * 0.5);
}

#[test]
fn sprint_swim_follows_negative_60_deg_pitch_across_frame_rates() {
    let w = deep_water();
    let pitch = -60.0_f32.to_radians();
    let run = |fps: f32| {
        let mut p = Player::new(Vec3::new(0.5, -5.0, 0.5), PlayerConfig::default());
        p.look.pitch = pitch;
        let input = FrameInput {
            movement: MoveInput {
                forward: 1.0,
                sprint: true,
                ..Default::default()
            },
            ..Default::default()
        };
        for _ in 0..(fps * 2.0).round() as u32 {
            p.update(&w, &input, 1.0 / fps);
        }
        p.body.pos
    };
    let (a, b, c) = (run(30.0), run(60.0), run(144.0));
    let dive = -5.0 - b.y;
    assert!(
        (4.5..=6.5).contains(&dive),
        "俯仰 -60° 疾跑游泳 2 s 应明显下潜，实际下潜 {dive:.3}"
    );
    assert!(
        (a - b).length() < 0.08 && (b - c).length() < 0.08,
        "三帧率轨迹应一致: {a:?} {b:?} {c:?}"
    );
}

#[test]
fn sneak_in_water_sinks_twice_as_fast_as_idle_across_frame_rates() {
    let w = deep_water();
    let cfg = PlayerConfig::default();
    let sink_vel = |fps: f32, sneak: bool| {
        let mut p = Player::new(Vec3::new(0.5, -4.0, 0.5), cfg.clone());
        let input = FrameInput {
            movement: MoveInput {
                sneak,
                ..Default::default()
            },
            ..Default::default()
        };
        for _ in 0..(fps * 1.5).round() as u32 {
            p.update(&w, &input, 1.0 / fps);
        }
        p.body.vel.y
    };
    let idle = sink_vel(60.0, false);
    let sneak = sink_vel(60.0, true);
    assert!((idle + cfg.sink_speed).abs() < 0.03, "idle={idle}");
    assert!((sneak + cfg.sink_speed * 2.0).abs() < 0.03, "sneak={sneak}");
    let (s30, s144) = (sink_vel(30.0, true), sink_vel(144.0, true));
    assert!((s30 - sneak).abs() < 0.03 && (s144 - sneak).abs() < 0.03);
}

#[test]
fn twenty_block_plunge_into_water_arrests_within_three_blocks_across_frame_rates() {
    let w = deep_water();
    let cfg = PlayerConfig::default();
    let plunge = |fps: f32| {
        let mut p = Player::new(Vec3::new(0.5, 20.0, 0.5), cfg.clone());
        let hold_up = FrameInput {
            movement: MoveInput {
                jump: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut min_y = 20.0_f32;
        for _ in 0..(fps * 3.0).round() as u32 {
            p.update(&w, &hold_up, 1.0 / fps);
            min_y = min_y.min(p.body.pos.y as f32);
        }
        // 水面在 y = 1.0（y = 0 的整格水顶面）。
        1.0 - min_y
    };
    let (d30, d60, d144) = (plunge(30.0), plunge(60.0), plunge(144.0));
    for (fps, d) in [(30, d30), (60, d60), (144, d144)] {
        assert!(d <= 3.0, "{fps} Hz 20 格跳水下沉过深: {d:.3} 格");
    }
    assert!(
        (d30 - d60).abs() < 0.15 && (d60 - d144).abs() < 0.15,
        "三帧率入水深度应一致: {d30:.3} {d60:.3} {d144:.3}"
    );
}

#[test]
fn shallow_flowing_water_slows_walking_without_entering_swim() {
    let mut w = GridView::flat();
    for x in -2..=2 {
        for z in -10..=2 {
            w.shallow_water(CellVec::new(x, 0, z), 0.35);
        }
    }
    let cfg = PlayerConfig::default();
    let mut b = mw_player::Body::new(Vec3::new(0.5, 0.0, 0.5), &cfg);
    let fwd = MoveInput {
        forward: 1.0,
        ..Default::default()
    };
    for _ in 0..120 {
        b.step(&w, &cfg, 0.0, &fwd, DT);
    }
    assert!(!b.in_liquid, "浅水不应进入游泳状态");
    let expected = cfg.walk_speed * cfg.shallow_water_speed_scale;
    let speed = Vec2::new(b.vel.x, b.vel.z).length();
    assert!(
        (speed - expected).abs() < 0.05,
        "浅水步行速度应为 {expected:.2}，实际 {speed:.2}"
    );
}
