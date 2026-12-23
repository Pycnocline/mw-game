//! 延迟脚下块、重叠预测、入队失败与重复回执回归。

use super::*;
use glam::DVec3;
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry, LocalPos, AIR};
use std::num::NonZeroU64;

struct PendingSource;
impl ChunkSource for PendingSource {
    fn generate(&self, _: ChunkPos) -> Chunk {
        panic!("不能生成空气占位")
    }
    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

pub(super) fn remote() -> VoxelGame {
    VoxelGame::open_remote(
        &Models::default(),
        Arc::new(PendingSource),
        Vec3::ZERO,
        StreamConfig {
            threads: 1,
            radius_h: 1,
            radius_v: 1,
            ..Default::default()
        },
        PackConfig::default(),
    )
    .unwrap()
}

#[test]
fn frozen_until_real_floor_and_headroom_are_installed() {
    let mut game = remote();
    let input = FrameInput {
        attack_held: true,
        use_pressed: true,
        ..Default::default()
    };
    let _ = game.frame(&input, 0.1);
    assert_eq!(game.player.body.pos, DVec3::ZERO);
    game.apply_remote_spawn([2.5, 16., 3.5]);
    game.apply_remote_chunk(ChunkPos::new(0, 1, 0), Chunk::default());
    for _ in 0..48 {
        let frame = game.frame(&input, 0.1);
        assert!(frame.placed.is_none());
        assert!(!game.remote_ready());
        assert_eq!(game.player.body.pos, DVec3::new(2.5, 16., 3.5));
        assert_eq!(game.player.body.vel, Vec3::ZERO);
        assert_eq!(game.block(BlockPos::new(2, 15, 3)), None);
    }
    let mut chunk = Chunk::default();
    chunk.set(
        LocalPos::new(2, 15, 3),
        game.registry.lookup("base:stone").unwrap(),
    );
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), chunk);
    assert!(game.remote_ready());
    let _ = game.frame(&FrameInput::default(), 0.05);
    assert!(game.player.body.on_ground);
    game.suspend_remote();
    assert!(!game.remote_ready());
    // 冻结期间换来的区块也要让界面知道。
    let (before, _) = game.frame_events();
    let replaced = ChunkPos::new(0, 0, 0);
    game.apply_remote_chunk(replaced, Chunk::default());
    let _ = game.frame(&FrameInput::default(), 0.05);
    let (frame, events) = game.frame_events();
    assert_eq!(frame, before + 1);
    assert!(events.contains(&mw_world::WorldEvent::ChunkLoaded(replaced)));
    game.apply_remote_spawn([2.5, 16., 3.5]);
    assert!(!game.remote_ready(), "重连不能沿用旧碰撞");
}

#[test]
fn rejection_replays_later_prediction_and_unknown_waits_for_baseline() {
    let mut game = remote();
    let at = BlockPos::new(4, 3, 3);
    let stone = game.registry.lookup("base:stone").unwrap();
    let sand = game.registry.lookup("base:sand").unwrap();
    game.apply_remote_spawn([2.5, 2., 3.5]);
    game.apply_remote_chunk(at.chunk(), Chunk::default());
    assert!(game.predict_remote_edit(at, stone));
    assert!(game.predict_remote_edit(at, sand));
    let mut id = 0;
    game.send_remote_edits(|_, _, _| {
        id += 1;
        NonZeroU64::new(id)
    });
    let first = NonZeroU64::new(1).unwrap();
    let second = NonZeroU64::new(2).unwrap();
    game.reject_remote_edit(first);
    game.reject_remote_edit(first);
    assert_eq!(game.block(at), Some(sand));
    let mut changed = Chunk::default();
    changed.set(at.local(), stone);
    game.apply_remote_chunk(at.chunk(), changed);
    assert_eq!(game.block(at), Some(sand));
    game.reject_remote_edit(second);
    assert_eq!(game.block(at), Some(stone), "以最新权威状态为准");
    assert!(game.predict_remote_edit(at, AIR));
    game.send_remote_edits(|_, _, _| None);
    assert_eq!(game.block(at), Some(stone), "入队失败只撤销本次预测");
    assert!(game.predict_remote_edit(at, sand));
    let key = NonZeroU64::new(3).unwrap();
    game.send_remote_edits(|_, _, _| Some(key));
    game.await_remote_snapshot(key);
    game.reject_remote_edit(key);
    assert_eq!(game.block(at), Some(sand));
    game.apply_remote_chunk(at.chunk(), Chunk::default());
    game.reject_remote_edit(key);
    assert_eq!(game.block(at), Some(AIR));
}

#[test]
fn dimension_change_drops_streamed_chunks_predictions_and_follows_the_new_dimension() {
    let mut game = remote();
    let at = BlockPos::new(4, 3, 3);
    let stone = game.registry.lookup("base:stone").unwrap();
    game.apply_remote_spawn([2.5, 2., 3.5]);
    game.apply_remote_chunk(at.chunk(), Chunk::default());
    assert!(game.loaded_chunks().contains(&at.chunk()));
    assert!(game.predict_remote_edit(at, stone));
    assert_eq!(game.active_dimension_slug(), crate::main_dimension_slug());

    let deep = mw_worldgen::dimension::DimensionId::parse("expedition:deep").unwrap();
    game.build.select(at, at);
    game.enter_remote_dimension(&deep);
    assert!(game.take_selection().is_none(), "旧维度里框的角不带过来");
    assert_eq!(game.active_dimension(), &deep);
    assert_eq!(game.active_dimension_slug(), "expedition-deep");
    // 区块在下一帧的流式更新里连同网格撤销，旧维度的预测不再留在待发队列里。
    let _ = game.frame(&FrameInput::default(), 0.05);
    assert!(!game.loaded_chunks().contains(&at.chunk()));
    let mut sent = 0;
    game.send_remote_edits(|_, _, _| {
        sent += 1;
        NonZeroU64::new(sent)
    });
    assert_eq!(sent, 0, "旧维度的预测不得发往新维度");

    // 新落点到达前不开放移动；之后新维度的区块照常安装。
    game.apply_remote_spawn([2.5, 2., 3.5]);
    assert!(!game.remote_ready());
    game.apply_remote_chunk(at.chunk(), Chunk::default());
    assert!(game.loaded_chunks().contains(&at.chunk()));
}

#[test]
fn predict_remote_place_skips_same_block() {
    let mut game = remote();
    let at = BlockPos::new(4, 3, 3);
    let stone = game.registry.lookup("base:stone").unwrap();
    let mut chunk = Chunk::default();
    chunk.set(at.local(), stone);
    game.apply_remote_spawn([2.5, 2., 3.5]);
    game.apply_remote_chunk(at.chunk(), chunk);
    assert!(!game.predict_remote_place(at, stone, None));
    assert!(!game.predict_remote_place(
        at,
        stone,
        Some(RemoteClick {
            pos: [4, 2, 3],
            face: 2,
            look: 0xFF,
        })
    ));
    let mut sent = 0;
    game.send_remote_edits(|_, _, _| {
        sent += 1;
        NonZeroU64::new(sent)
    });
    assert_eq!(sent, 0, "同格同方块不得记录预测或发请求");
}

#[test]
fn remote_instance_disables_clean_chunk_cache() {
    let game = remote();
    let stats = game.dim.streamer.clean_cache_stats();
    assert_eq!(stats.budget_bytes, 0);
    assert_eq!(stats.entries, 0);
    assert_eq!(stats.inserts, 0);
}
