//! 被打死的生物先倒下再消失。

#![cfg(feature = "combat")]

use mw_play::{combat_pack, Mode, PackConfig, Survival, VoxelGame, MOB_WANDERER_KIND};
use mw_player::FrameInput;
use mw_runtime::Residency;
use mw_stream::StreamConfig;
use std::time::Duration;

#[test]
fn a_cleared_mob_topples_before_it_is_gone() {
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
    let p = eye + game.player().look.direction() * 2.0;
    let mm = [p.x, eye.y.floor() - 1.0, p.z].map(|v| (v * 1_000.) as i32);
    let id = game
        .spawn_actor_kind(MOB_WANDERER_KIND, mm, Some(Residency::Persistent))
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
    assert!(game.actor_record(id).is_none());
    std::thread::sleep(Duration::from_millis(250));
    let draws = game.actor_draws(&game.actor_instances(1.0));
    let fallen = draws.iter().find(|d| d.actor.id == id).expect("还在往下倒");
    assert!(fallen.tip.roll > 0.3, "歪了 {}", fallen.tip.roll);
    assert!(
        fallen.hurt > 0.9,
        "倒地阶段应保持满强度红闪: {}",
        fallen.hurt
    );
    std::thread::sleep(Duration::from_millis(400));
    let draws = game.actor_draws(&game.actor_instances(1.0));
    let fading = draws
        .iter()
        .find(|d| d.actor.id == id)
        .expect("正在下沉缩小");
    assert!(fading.tip.sink > 0.0, "下沉量应 > 0: {}", fading.tip.sink);
    assert!(
        fading.tip.shrink > 0.0,
        "缩小量应 > 0: {}",
        fading.tip.shrink
    );
    std::thread::sleep(Duration::from_millis(450));
    let out = game.frame(&FrameInput::default(), 0.01);
    let draws = game.actor_draws(&game.actor_instances(1.0));
    assert!(draws.iter().all(|d| d.actor.id != id), "1.0 s 动画完就消失");
    assert!(
        out.fx_events
            .iter()
            .any(|e| matches!(e, mw_play::FxEvent::ActorDeath { .. })),
        "结束时应发射死亡烟团事件"
    );
}
