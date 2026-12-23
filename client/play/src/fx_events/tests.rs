//! 统一表现事件单元测试：远端破坏差分去重、爆炸事件与受击/死亡事件钩子。

use super::*;
use crate::game::VoxelGame;
use mw_player::Camera;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

#[test]
fn remote_break_deduplicates_local_prediction_and_emits_other_players() {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::new(7, cfg).unwrap();
    let stone = g.registry().lookup("base:stone").unwrap();
    g.fx.note_local_break([1, 2, 3]);
    g.fx.note_remote_break([1, 2, 3], stone);
    g.fx.note_remote_break([4, 5, 6], stone);
    g.emit_actor_hit_fx([2.0, 3.0, 4.0]);
    g.emit_actor_death_fx([5.0, 6.0, 7.0]);

    let cam = Camera {
        eye: glam::DVec3::ZERO,
        yaw: 0.0,
        pitch: 0.0,
        fov_scale: 1.0,
    };
    let events = g.collect_fx_events(FxInputs {
        mining: MiningEvent::Idle,
        pre_break: None,
        placed: None,
        space_cue: None,
        entered_liquid: true,
        left_liquid: false,
        died: false,
        camera: &cam,
    });
    assert!(events.iter().any(|e| matches!(
        e,
        FxEvent::BlockBreak { at, name, .. }
            if *at == [4.5, 5.5, 6.5] && name == "base:stone"
    )));
    assert!(!events
        .iter()
        .any(|e| matches!(e, FxEvent::BlockBreak { at, .. } if *at == [1.5, 2.5, 3.5])));
    assert!(events.iter().any(|e| matches!(e, FxEvent::ActorHit { .. })));
    assert!(events
        .iter()
        .any(|e| matches!(e, FxEvent::ActorDeath { .. })));
    assert!(events
        .iter()
        .any(|e| matches!(e, FxEvent::WaterEnter { .. })));

    let _ = BlockPos::new(0, 0, 0);
}
