//! 联机攻击选目标：只挑射程内、视线上、方块之前的敌怪，并受冷却约束。

use super::super::tests::remote;
use super::*;
use crate::remote_life::RemoteActor;
use glam::Vec3;
use mw_world::{environment::Environment, Chunk, ChunkPos};

fn actor(id: u64, kind: &str, at: Vec3) -> RemoteActor {
    RemoteActor {
        id,
        kind: kind.to_owned(),
        pos_mm: at.to_array().map(|v| (v * 1000.) as i32),
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    }
}

fn swing() -> FrameInput {
    FrameInput {
        attack_held: true,
        ..Default::default()
    }
}

/// 出生点与脚下、头顶区块都装好，远端帧才会推进。
fn ready(game: &mut VoxelGame) {
    game.apply_remote_spawn([2.5, 16., 3.5]);
    game.apply_remote_chunk(ChunkPos::new(0, 1, 0), Chunk::default());
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
}

/// 视线正前方 `dist` 米、脚底落在视线高度以下的位置。
fn ahead(game: &VoxelGame, dist: f32) -> Vec3 {
    let eye = game.player.body.pos + Vec3::Y * 1.6;
    let at = eye + game.player.look.direction() * dist;
    at - Vec3::Y * 0.9
}

#[test]
fn attack_targets_mob_on_the_view_ray_with_cooldown() {
    let mut game = remote();
    ready(&mut game);
    let near = ahead(&game, 2.0);
    game.apply_remote_wildlife(
        1,
        1,
        Environment::new(24_000).unwrap(),
        [actor(7, MOB, near)],
    );
    let _ = game.frame(&swing(), 0.05);
    assert_eq!(
        game.remote_attack_cmd(),
        Some(RemoteCmd::Attack { actor_id: 7 })
    );
    assert_eq!(game.remote_attack_cmd(), None, "取走后不重复");
    let _ = game.frame(&swing(), 0.05);
    assert_eq!(game.remote_attack_cmd(), None, "冷却内不再挥击");
    for _ in 0..9 {
        let _ = game.frame(&FrameInput::default(), 0.05);
    }
    // 空区块里玩家会下落，按新视线重放一次敌怪位置再挥击。
    let near = ahead(&game, 2.0);
    game.apply_remote_wildlife(
        2,
        2,
        Environment::new(24_000).unwrap(),
        [actor(7, MOB, near)],
    );
    let _ = game.frame(&swing(), 0.05);
    assert!(game.remote_attack_cmd().is_some(), "冷却走完后再次挥击");
}

#[test]
fn attack_ignores_out_of_reach_and_non_mob_actors() {
    let mut game = remote();
    ready(&mut game);
    let far = ahead(&game, 40.0);
    let calm = ahead(&game, 2.0);
    game.apply_remote_wildlife(
        1,
        1,
        Environment::new(24_000).unwrap(),
        [actor(1, MOB, far), actor(2, "base:wanderer", calm)],
    );
    let _ = game.frame(&swing(), 0.05);
    assert_eq!(game.remote_attack_cmd(), None);
}

const MOB: &str = "base:mob_wanderer";

/// 联机没有本地模拟时钟，闪红也要自己退掉。
#[test]
fn the_red_flash_wears_off_online() {
    let mut game = crate::remote::tests::remote();
    game.flash_actor(7);
    assert!(game.actor_is_flashing(7));
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(!game.actor_is_flashing(7), "过了闪红时间还是红的");
}
