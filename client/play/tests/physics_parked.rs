//! 停放维度里物理与生物保持冻结：回到该维度时不把停放的那段时间当欠时一口气补算。

use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_runtime::Residency;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};
use mw_worldgen::dimension::{DimensionDef, DimensionId};
use mw_worldgen::versioning::GeneratorPin;

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn frames(g: &mut VoxelGame, n: usize, dt: f32) {
    for _ in 0..n {
        g.frame(&FrameInput::default(), dt);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

#[test]
fn physics_and_actors_stay_frozen_while_their_dimension_is_parked() {
    let mut g = VoxelGame::new(11, cfg()).unwrap();
    g.allow_flight(true);
    frames(&mut g, 200, 1.0 / 64.0);
    let deep = DimensionId::parse("pack:deep").unwrap();
    g.create_dimension(DimensionDef {
        id: deep.clone(),
        pin: GeneratorPin::default(),
        spawn: None,
    })
    .unwrap();

    // 主维度里：半空放一块沙、生成一只游走者，然后立刻离开。
    let f = g.player().body.pos;
    let (x, z) = (f.x.floor() as i32 + 2, f.z.floor() as i32);
    let ground = (0..f.y.floor() as i32 + 5)
        .rev()
        .map(|y| BlockPos::new(x, y, z))
        .find(|&p| g.block(p).is_some_and(|b| b != AIR))
        .unwrap();
    let sand_at = BlockPos::new(x, ground.y + 8, z);
    let sand = g.registry().lookup("base:sand").unwrap();
    g.set_block(sand_at, sand);
    let id = g.spawn_passive_actor(
        [x * 1000, (ground.y + 1) * 1000, (z + 2) * 1000],
        Residency::Persistent,
    );
    let actor_before = g.actor_record(id).unwrap().pose;
    let left_at = g.global_time_ms();

    g.switch_dimension(&deep).unwrap();
    frames(&mut g, 80, 1.0 / 16.0);
    assert_eq!(g.global_time_ms() - left_at, 5_000);
    g.switch_dimension(&DimensionId::main()).unwrap();

    // 回来的第一帧不给时间：停放的 5 秒不是欠时，沙一格不落，生物原地不动。
    g.frame(&FrameInput::default(), 0.0);
    assert_eq!(g.block(sand_at), Some(sand), "沙没有被一口气补落");
    let p = g.physics_progress();
    assert_eq!(p.now_ms, g.global_time_ms());
    assert!(p.owed_fluid_ms < 50 && p.owed_fall_ms < 60, "{p:?}");
    assert_eq!(
        g.actor_record(id).unwrap().pose,
        actor_before,
        "生物原地不动"
    );
    assert_eq!(g.actor_sim_ms(), g.global_time_ms());

    // 之后照常推进：沙落下，生物开始走。
    frames(&mut g, 128, 1.0 / 32.0);
    assert_ne!(g.block(sand_at), Some(sand), "沙开始下落");
    assert_ne!(g.actor_record(id).unwrap().pose, actor_before, "生物继续走");
}
