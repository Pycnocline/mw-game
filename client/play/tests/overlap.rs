//! 模拟和上一帧展示的所有权交接。用两次消息确认确有重叠，不靠耗时阈值猜测。
#![cfg(feature = "factory")]

use mw_items::{ItemStack, PlayerInv};
use mw_play::{
    Action, GameplayPack, InvOp, PackConfig, PlayerHost, PlayerRecord, ThreadBudget, VoxelGame,
};
use mw_player::FrameInput;
use mw_runtime::{local::Interval, Stage};
use mw_stream::StreamConfig;
use mw_world::{Chunk, ChunkPos, ChunkSource, World, WorldEvent};
use std::sync::{mpsc, Arc};
use std::{thread, time::Duration};

const LIMIT: Duration = Duration::from_secs(15);

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 1,
        ..Default::default()
    }
}

fn budget(sim: usize) -> ThreadBudget {
    ThreadBudget {
        sim,
        chunks: 1,
        reserved: 1,
    }
}

struct Rendezvous {
    entered: mpsc::Sender<thread::ThreadId>,
    release: mpsc::Receiver<()>,
}

impl GameplayPack for Rendezvous {
    fn id(&self) -> &'static str {
        "test:frame_handoff"
    }

    fn step(&mut self, _: Stage, _: &mut World, _: &[WorldEvent], interval: Interval) -> bool {
        if interval.to > interval.from {
            self.entered.send(thread::current().id()).unwrap();
            self.release.recv_timeout(LIMIT).unwrap();
        }
        false
    }
}

#[test]
fn presentation_reads_the_last_snapshot_while_the_next_one_is_being_built() {
    let (entered, started) = mpsc::channel();
    let (finish, release) = mpsc::channel();
    let mut packs = PackConfig::default();
    packs.packs.push(Box::new(Rendezvous { entered, release }));
    let mut game = VoxelGame::open_with_packs_and_budget(
        &Default::default(),
        None,
        7,
        cfg(),
        Default::default(),
        packs,
        budget(2),
    )
    .unwrap();
    let previous = game.production_snapshot();
    let caller = thread::current().id();
    let (_, seen, times) = game.frame_overlapped(&FrameInput::default(), 0.125, || {
        assert_eq!(thread::current().id(), caller);
        assert_ne!(started.recv_timeout(LIMIT).unwrap(), caller);
        finish.send(()).unwrap();
        previous.now_ms
    });
    assert!(times.overlapped);
    assert_eq!(game.production_snapshot().now_ms, seen + 125);
    assert_eq!(game.global_time_ms(), seen + 125);
    let (_, _, paused) = game.frame_overlapped(&FrameInput::default(), 0., || {});
    assert!(!paused.overlapped);
    assert_eq!(game.global_time_ms(), seen + 125);
}

#[test]
fn inventory_edits_are_committed_once_before_the_joined_world_is_saved() {
    let dir = std::env::temp_dir().join(format!("mw-frame-overlap-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let open = |threads| {
        VoxelGame::open_profile_with_budget(
            &Default::default(),
            Some(dir.clone()),
            7,
            cfg(),
            Default::default(),
            budget(threads),
        )
        .unwrap()
    };
    let mut game = open(2);
    let items = game.shared_catalog().0;
    let dirt = ItemStack::new(items.id("dirt").unwrap(), 9);
    let mut player = PlayerHost::new(items, PlayerInv::new());
    player.survival().give_all([dirt]);
    let mut displays = 0;
    for slot in [0, 5] {
        game.queue_action(Action::Inv(InvOp {
            kind: 0,
            slot,
            slot2: 0,
            button: 0,
        }));
        let (_, _, t) = game.frame_with_overlapped(
            &FrameInput::default(),
            0.125,
            &mut player.survival(),
            || displays += 1,
        );
        assert!(t.overlapped);
        let edits = game.take_action_results();
        assert_eq!(edits.len(), 1);
        assert!(edits[0].outcome.is_ok());
    }
    assert_eq!(displays, 2);
    assert_eq!(player.inv().inv.get(0), None);
    assert_eq!(player.inv().inv.get(5), Some(dirt));
    let record = PlayerRecord {
        player: Some(player.encode()),
        ..Default::default()
    };
    game.stage_player_record(&record);
    let now = game.global_time_ms();
    game.save().unwrap();
    drop(game);
    let mut restored = open(1);
    assert_eq!(restored.player_record().record, record);
    assert_eq!(restored.global_time_ms(), now);
    let (_, _, timing) = restored.frame_overlapped(&FrameInput::default(), 0.125, || {});
    assert!(!timing.overlapped);
    assert_eq!(timing.simulation, timing.wait);
    assert_eq!(restored.global_time_ms(), now + 125);
    drop(restored);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn remote_session_never_starts_local_simulation() {
    struct Empty;
    impl ChunkSource for Empty {
        fn generate(&self, _: ChunkPos) -> Chunk {
            Chunk::default()
        }
    }
    let mut game = VoxelGame::open_remote_with_budget(
        &Default::default(),
        Arc::new(Empty),
        glam::Vec3::ZERO,
        cfg(),
        PackConfig::default(),
        budget(4),
    )
    .unwrap();
    assert!(!game.can_overlap());
    let (_, _, timing) = game.frame_overlapped(&FrameInput::default(), 0.125, || {});
    assert!(!timing.overlapped);
}
