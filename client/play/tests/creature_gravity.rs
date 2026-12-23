//! 从游戏入口核对：悬空的生物和敌怪都按底座统一重力下落，转身不打断下落。

#![cfg(feature = "combat")]

use mw_play::{combat_pack, PackConfig, VoxelGame, MOB_WANDERER_KIND};
use mw_player::FrameInput;
use mw_runtime::Residency;
use mw_stream::StreamConfig;
use std::time::Duration;

fn open() -> VoxelGame {
    let stream = StreamConfig {
        radius_h: 2,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let packs = PackConfig::with_packs(vec![combat_pack()]);
    let mut game = VoxelGame::open_with_packs(
        &Default::default(),
        None,
        303,
        stream,
        Default::default(),
        packs,
    )
    .unwrap();
    for _ in 0..180 {
        game.frame(&FrameInput::default(), 0.);
        std::thread::sleep(Duration::from_millis(2));
    }
    for _ in 0..40 {
        game.frame(&FrameInput::default(), 0.05);
    }
    game
}

#[test]
fn creatures_and_mobs_gain_speed_at_the_shared_gravity() {
    let mut game = open();
    let feet = game.player().body.pos.as_vec3();
    for (i, kind) in ["base:wanderer", MOB_WANDERER_KIND].into_iter().enumerate() {
        let at = [feet.x + 3. + 2. * i as f32, feet.y + 20., feet.z];
        let mm = at.map(|v| (v * 1_000.) as i32);
        let id = game
            .spawn_actor_kind(kind, mm, Some(Residency::Persistent))
            .expect("种类已登记");
        for _ in 0..10 {
            game.frame(&FrameInput::default(), 0.05);
        }
        let pose = game.actor_record(id).expect("还在").pose;
        let dropped = mm[1] - pose.pos_mm[1];
        // 半秒自由落体 2.5 格、速度 10 格每秒；帧与步界错开时差一步。
        assert!((2_000..=3_100).contains(&dropped), "{kind} 掉了 {dropped}");
        let vy = pose.vel_mm_s[1];
        assert!((-11_000..=-9_000).contains(&vy), "{kind} 速度 {vy}");
    }
}
