//! 命令用的游戏操作：传送、出生点、飞行许可、速度倍率。
#[allow(dead_code)]
mod common;
use common::cfg;
use glam::Vec3;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use std::time::{Duration, Instant};

fn settle(g: &mut VoxelGame) {
    let deadline = Instant::now() + Duration::from_secs(60);
    let settled = |g: &VoxelGame| g.player().body.on_ground && !g.teleporting();
    while Instant::now() < deadline && !settled(g) {
        g.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn spawn_seed_and_speed_are_reported() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    assert_eq!(g.seed(), 7);
    assert!((g.spawn() - g.player().body.pos).length() < 0.01);
    g.set_speed_scale(2.5);
    assert_eq!(g.speed_scale(), 2.5);
}

#[test]
fn flight_needs_permission_and_ends_when_it_is_withdrawn() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    assert!(!g.set_flying(true));
    g.allow_flight(true);
    assert!(g.set_flying(true) && g.flying());
    g.allow_flight(false);
    g.frame(&FrameInput::default(), 1. / 60.);
    assert!(!g.flying());
}

#[test]
fn teleport_far_away_waits_for_chunks_then_stands_on_the_ground() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    settle(&mut g);
    let target = Vec3::new(400.5, 60.0, -300.5);
    g.teleport(target);
    assert!(g.teleporting());
    settle(&mut g);
    let p = g.player().body.pos;
    assert!(!g.teleporting(), "传送应当完成");
    assert!((p.x as f32 - target.x).abs() < 0.01 && (p.z as f32 - target.z).abs() < 0.01);
    assert!(
        p.y.is_finite() && g.player().body.on_ground,
        "站在地上：{p:?}"
    );
}

#[test]
fn settle_teleport_waits_when_upper_head_cell_is_unloaded() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    settle(&mut g);
    let p = g.player().body.pos;
    let (x, z) = (p.x.floor() as i32, p.z.floor() as i32);
    let mut y = p.y.floor() as i32;
    while g.block(mw_world::BlockPos::new(x, y + 1, z)).is_some() {
        y += 1;
        assert!(y < p.y.floor() as i32 + 512, "应当能找到已加载区块顶部");
    }
    let target = Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5);
    g.teleport(target);
    g.frame(&FrameInput::default(), 0.0);
    assert!(g.teleporting(), "头顶格未加载时不应提前结束传送");
    assert!((g.player().body.pos.y as f32 - target.y).abs() < 0.01);
}
