//! #2672 回归测试：熔星炉维修环受主世界重力作用，环顶起跳立即减速并平滑落回，
//! 环底（内侧倒挂）与环侧在磁力靴约束下仍可稳定站立行走。
use super::DT;
use mw_play::VoxelGame;
use mw_player::{FrameInput, MoveInput};
use mw_space_store::SpaceKey;

/// 在当前已站稳于熔星炉环顶（外侧 `z ≈ 50`）或内侧倒挂位置（`z ≈ 10.5`）时校验 #2672。
pub fn check_top_jump(game: &mut VoxelGame, key: SpaceKey) {
    assert!(!game.is_ring_vacuum(key), "熔星炉维修环不得标记为真空");
    let g = f64::from(game.player().cfg.gravity);
    // 稳站于环顶外侧（面向主世界天空），按一次跳后松开所有按键。
    for _ in 0..30 {
        game.frame(&FrameInput::default(), DT);
    }
    let (on, start) = game.on_space().expect("起跳前应站在熔星炉环上");
    assert_eq!(on, key);
    assert!(game.player().body.on_ground, "起跳前必须站稳");
    let (_, up) = game.space_view().expect("应有空间视图");
    assert!(up.y > 0.8, "起跳点应位于环顶外侧（法线朝上）：{up}");

    let jump_in = FrameInput {
        movement: MoveInput {
            jump: true,
            ..MoveInput::default()
        },
        ..FrameInput::default()
    };
    let idle = FrameInput::default();
    game.frame(&jump_in, DT);
    let mut prev_vy = f64::from(game.on_space_motion().expect("刚起跳仍在环上").1.vel.y);
    let mut max_h = game.on_space().expect("刚起跳仍在环上").1.y - start.y;
    let mut landed = false;
    let mut decel_samples = Vec::new();
    for frame in 1..=180 {
        game.frame(&idle, DT);
        let (now_key, motion) = game
            .on_space_motion()
            .expect("环顶起跳不应飘离 16 格脱离大环");
        assert_eq!(now_key, key);
        let h = motion.pos.y - start.y;
        max_h = max_h.max(h);
        assert!(h < 4.0, "第 {frame} 帧飘得过高：h={h}, max_h={max_h}");
        let vy = f64::from(motion.vel.y);
        if frame <= 10 && !game.player().body.on_ground {
            decel_samples.push((prev_vy - vy) / f64::from(DT));
        }
        prev_vy = vy;
        if frame > 5 && game.player().body.on_ground && h.abs() < 0.05 {
            landed = true;
            break;
        }
    }
    assert!(landed, "起跳后应在 3 秒内落回环顶，max_h={max_h}");
    assert!(
        (0.5..3.0).contains(&max_h),
        "环顶起跳最高点应接近主世界跳高（~1.27 格）且远低于 16 格：{max_h}"
    );
    let avg_decel: f64 = decel_samples.iter().sum::<f64>() / decel_samples.len() as f64;
    assert!(
        (avg_decel - g).abs() / g < 0.15,
        "环顶起跳后竖直减速度应接近主世界重力 {g}，实测 {avg_decel:.2} ({decel_samples:?})"
    );
}
