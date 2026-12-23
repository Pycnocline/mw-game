//! 单机水平边界拦截、提示节流、非法传送与 `/setblock` 统一上限测试。

#[allow(dead_code)]
mod common;
use common::cfg;
use glam::{IVec3, Vec3};
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_world::{HORIZONTAL_LIMIT, HORIZONTAL_LIMIT_F32};

#[test]
fn player_crossing_horizontal_boundary_is_clamped_and_hinted_without_spam() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    let limit_text = HORIZONTAL_LIMIT.to_string();

    g.player_mut().body.pos = Vec3::new(HORIZONTAL_LIMIT_F32 + 10_000.0, 64.0, 0.0).as_dvec3();
    g.player_mut().body.vel = Vec3::new(50.0, 0.0, 0.0);
    let out1 = g.frame(&FrameInput::default(), 1.0 / 60.0);
    assert_eq!(g.player().body.pos.x, f64::from(HORIZONTAL_LIMIT_F32));
    assert_eq!(g.player().body.vel.x, 0.0);
    assert!(
        out1.notices.iter().any(|n| n.contains(&limit_text)),
        "首次触界应给出含边界值的提示：{:?}",
        out1.notices
    );

    // 紧接着的下一帧再次贴边外推，不应刷屏重复提示。
    g.player_mut().body.vel = Vec3::new(50.0, 0.0, 0.0);
    let out2 = g.frame(&FrameInput::default(), 1.0 / 60.0);
    assert_eq!(g.player().body.pos.x, f64::from(HORIZONTAL_LIMIT_F32));
    assert!(
        !out2.notices.iter().any(|n| n.contains(&limit_text)),
        "冷却期内不应重复刷屏：{:?}",
        out2.notices
    );
}

#[test]
fn invalid_teleports_do_not_move_player_or_panic() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    let before = g.player().body.pos;
    for bad in [
        Vec3::new(1e30, 64.0, 0.0),
        Vec3::new(f32::NAN, 64.0, 0.0),
        Vec3::new(f32::INFINITY, 64.0, 0.0),
        Vec3::new(f32::NEG_INFINITY, 64.0, 0.0),
        Vec3::new(i32::MAX as f32, 64.0, 0.0),
    ] {
        g.teleport(bad);
        assert!(!g.teleporting(), "非法传送不应进入等待态：{bad:?}");
        assert_eq!(g.player().body.pos, before);
    }
    let out = g.frame(&FrameInput::default(), 0.0);
    assert!(
        out.notices
            .iter()
            .any(|n| n.contains(&HORIZONTAL_LIMIT.to_string())),
        "非法传送后应有提示：{:?}",
        out.notices
    );
}

#[test]
fn setblock_uses_unified_horizontal_limit() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    // 超过旧 3000 万限制但在 HORIZONTAL_LIMIT 内，应报未加载而不是越界。
    let err_far = g
        .set_block_checked(IVec3::new(40_000_000, 64, 0), "stone")
        .unwrap_err();
    assert!(
        err_far.contains("加载") || err_far.to_ascii_lowercase().contains("loaded"),
        "超过旧 3000 万上限但在统一上限内应走未加载错误：{err_far}"
    );
    let err_oob = g
        .set_block_checked(IVec3::new(i32::MIN, 64, 0), "stone")
        .unwrap_err();
    assert!(
        err_oob.contains("超出") || err_oob.to_ascii_lowercase().contains("out of range"),
        "超过统一水平上限应报越界：{err_oob}"
    );
}
