//! 脚下空了的敌怪要掉到地上，创造模式里没有玩家可追也一样。

#![cfg(feature = "combat")]

use mw_play::{combat_pack, PackConfig, VoxelGame, MOB_WANDERER_KIND};
use mw_player::FrameInput;
use mw_runtime::Residency;
use mw_stream::StreamConfig;
use std::time::Duration;

#[test]
fn a_mob_left_in_the_air_drops_to_the_ground() {
    let stream = StreamConfig {
        radius_h: 2,
        radius_v: 1,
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
    let feet = game.player().body.pos;
    let mm = [feet.x + 3., feet.y + 8., feet.z].map(|v| (v * 1_000.) as i32);
    let id = game
        .spawn_actor_kind(MOB_WANDERER_KIND, mm, Some(Residency::Persistent))
        .expect("敌怪种类已登记");
    let height = |g: &VoxelGame| g.actor_record(id).expect("还在").pose.pos_mm[1];
    game.frame(&FrameInput::default(), 0.05);
    assert!(height(&game) < mm[1], "这一步就开始往下掉");
    for _ in 0..60 {
        game.frame(&FrameInput::default(), 0.05);
    }
    let landed = height(&game);
    assert!(landed < mm[1] - 3_000, "掉了下来：{landed}");
    game.frame(&FrameInput::default(), 0.5);
    assert!((height(&game) - landed).abs() <= 1_000, "落地后不再下坠");
}
