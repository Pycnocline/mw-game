//! 挨打的生物闪红；创造模式里一下清除任何生物。

#![cfg(feature = "combat")]

use mw_play::{combat_pack, Mode, PackConfig, Survival, VoxelGame, MOB_WANDERER_KIND};
use mw_player::FrameInput;
use mw_runtime::Residency;
use mw_stream::StreamConfig;
use std::time::Duration;

#[test]
fn creative_attack_removes_a_work_hound() {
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
    let items = game.shared_catalog().0;
    let mut inv = mw_items::PlayerInv::default();
    let eye = game.player().camera().eye.as_vec3();
    let ahead = game.player().look.direction();
    for kind in ["base:fauna_work_hound", MOB_WANDERER_KIND] {
        let p = eye + ahead * 2.0;
        let mm = [p.x, eye.y.floor() - 1.0, p.z].map(|v| (v * 1_000.) as i32);
        let id = game
            .spawn_actor_kind(kind, mm, Some(Residency::Persistent))
            .expect("种类已登记");
        game.player_mut().look.pitch = -0.4;
        let mut survival = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Creative,
        };
        let attack = FrameInput {
            attack_held: true,
            ..FrameInput::default()
        };
        game.frame_with(&attack, 0.01, &mut survival);
        assert!(game.actor_record(id).is_none(), "{kind} 应该一下清掉");
        game.frame(&FrameInput::default(), 0.5);
    }
}
