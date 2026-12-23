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
        hurt_seq: 0,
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
    let eye = game.player.body.pos.as_vec3() + Vec3::Y * 1.6;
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

/// 联机没有本地模拟时钟（`now_ms() == 0`），闪红也要按表现时钟自己退掉。
#[test]
fn the_red_flash_wears_off_online() {
    let mut game = crate::remote::tests::remote();
    assert_eq!(game.dim.simulation.now_ms(), 0);
    game.flash_actor(7);
    assert!(game.actor_is_flashing(7));
    assert!(game.actor_hurt(7) > 0.9);
    std::thread::sleep(std::time::Duration::from_millis(350));
    assert_eq!(game.dim.simulation.now_ms(), 0);
    assert!(!game.actor_is_flashing(7), "过了闪红时间还是红的");
    assert_eq!(game.actor_hurt(7), 0.0);
}

#[test]
fn remote_hurt_seq_triggers_flash_and_dedups_local_prediction() {
    let mut game = remote();
    ready(&mut game);
    let near = ahead(&game, 2.0);
    let make = |seq| {
        let mut a = actor(7, MOB, near);
        a.hurt_seq = seq;
        a
    };
    game.apply_remote_wildlife(1, 1, Environment::new(24_000).unwrap(), [make(0)]);
    assert_eq!(game.actor_hurt(7), 0.0);
    assert!(game.drain_hurt_events().is_empty());

    // 本地近战预测立即触发红闪和事件。
    game.predict_hurt_actor(7);
    assert!(game.actor_hurt(7) > 0.9);
    let predicted = game.drain_hurt_events();
    assert_eq!(predicted.len(), 1);
    assert!(predicted[0].predicted);

    // 服务端确认这 1 次命中：不重复叠加、不重复发火花事件。
    game.apply_remote_wildlife(2, 2, Environment::new(24_000).unwrap(), [make(1)]);
    assert!(game.drain_hurt_events().is_empty());

    // 爆炸或其他玩家再次伤害（hurt_seq = 2）：立即触发红闪和事件。
    game.apply_remote_wildlife(3, 3, Environment::new(24_000).unwrap(), [make(2)]);
    let remote_hits = game.drain_hurt_events();
    assert_eq!(remote_hits.len(), 1);
    assert!(!remote_hits[0].predicted);
    assert!(game.actor_hurt(7) > 0.9);
}

#[test]
fn remote_death_event_plays_animation_while_unload_vanishes() {
    let mut game = remote();
    ready(&mut game);
    let near = ahead(&game, 2.0);
    let env = || Environment::new(24_000).unwrap();

    // 1. 直接从集合中消失且无死亡事件：不播放动画。
    game.apply_remote_wildlife(1, 1, env(), [actor(11, MOB, near)]);
    game.apply_remote_wildlife(2, 2, env(), []);
    assert!(game.falling_actors().is_empty());

    // 2. 先收到死亡确认再移除，且重复序号不重播。
    game.apply_remote_wildlife(3, 3, env(), [actor(12, MOB, near)]);
    game.note_remote_deaths(&[(1, 12)]);
    game.apply_remote_wildlife(4, 4, env(), []);
    assert_eq!(game.falling_actors().len(), 1);
    game.note_remote_deaths(&[(1, 12)]);
    assert_eq!(game.falling_actors().len(), 1);

    // 3. 撤销区块：立即清掉残影。
    let pos = crate::remote_life::chunk(near.to_array().map(|v| (v * 1_000.0) as i32));
    game.revoke_remote_scene(pos);
    assert!(game.falling_actors().is_empty());
}
