//! 死后复活时，守在旁边的敌怪消失；之后一段时间里新来的不盯上玩家，过后照常追打。

#![cfg(feature = "combat")]

mod arena_kit;

use mw_items::PlayerInv;
use mw_play::{combat_pack, default_items, Mode, PackConfig, Survival, VoxelGame};
use mw_play::{DamageSource, MOB_WANDERER_KIND};
use mw_player::FrameInput;
use mw_runtime::Residency;
use mw_stream::StreamConfig;
use mw_world::environment::TimeOfDay;

fn run(g: &mut VoxelGame, s: &mut Survival<'_>, input: &FrameInput, secs: f32) {
    for _ in 0..(secs / 0.05) as usize {
        g.frame_with(input, 0.05, s);
    }
}

#[test]
fn reviving_clears_the_campers_then_shelters_for_a_minute() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let packs = PackConfig::with_packs(vec![combat_pack()]);
    let mut g = VoxelGame::open_with_packs(
        &Default::default(),
        None,
        303,
        cfg,
        Default::default(),
        packs,
    )
    .unwrap();
    for _ in 0..180 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    arena_kit::flatten(&mut g);
    // 正午不刷别的怪，场上只有测试放的这一只。
    g.set_time_of_day(TimeOfDay::Noon);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };

    // 打一下怪，结束进世界时的新手保护。
    let eye = g.player().camera().eye.as_vec3();
    let near = eye + g.player().look.direction() * 2.0;
    let feet = g.player().body.pos;
    let at = [near.x, feet.y as f32, near.z].map(|v| (v * 1_000.0) as i32);
    g.spawn_actor_kind(MOB_WANDERER_KIND, at, Some(Residency::Ephemeral))
        .unwrap();
    let aim = glam::Vec3::new(near.x, feet.y as f32 + 0.9, near.z) - eye;
    let aim = aim.normalize();
    g.player_mut().look.yaw = aim.x.atan2(-aim.z);
    g.player_mut().look.pitch = aim.y.asin();
    let swing = FrameInput {
        attack_held: true,
        ..FrameInput::default()
    };
    g.frame_with(&swing, 0.016, &mut s);
    let full = g.vitals_view().health;
    run(&mut g, &mut s, &FrameInput::default(), 4.0);
    assert!(g.vitals_view().health < full, "出过手，怪会打人");

    g.apply_damage(DamageSource::Fall, 1_000);
    g.frame_with(&FrameInput::default(), 0.016, &mut s);
    assert!(g.respawn());
    g.teleport(feet);
    g.frame_with(&FrameInput::default(), 0.016, &mut s);
    assert_eq!(g.active_actor_count(), 0, "守在复活点旁的怪没了");
    g.spawn_actor_kind(MOB_WANDERER_KIND, at, Some(Residency::Ephemeral))
        .unwrap();
    run(&mut g, &mut s, &FrameInput::default(), 20.0);
    assert_eq!(g.vitals_view().health, full, "刚复活，新来的怪不盯人");
    run(&mut g, &mut s, &FrameInput::default(), 50.0);
    assert!(g.vitals_view().health < full, "庇护过了照常追打");
}
