//! 联机蓝图：排活儿、够得着才发、读写设置。

use super::super::tests::remote;
use super::super::QuickReply;
use super::*;
use mw_world::{Chunk, ChunkPos};

fn game() -> VoxelGame {
    let mut game = remote();
    game.apply_remote_spawn([2.5, 3.0, 5.5]);
    let mut chunk = Chunk::default();
    let stone = game.registry.lookup("base:stone").unwrap();
    let crusher = game.registry.lookup("base:crusher").unwrap();
    for x in 0..16 {
        chunk.set(BlockPos::new(x, 2, 5).local(), stone);
    }
    chunk.set(BlockPos::new(3, 3, 3).local(), crusher);
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), chunk);
    assert!(game.remote_ready());
    game
}

#[test]
fn a_copy_reads_machine_settings_and_a_paste_waits_for_reach() {
    let mut game = game();
    let at = BlockPos::new(3, 3, 3);
    let bp = game.blueprint_copy(at, at).unwrap();
    game.read_remote_settings(at, at, &bp);
    game.build.blueprint = Some(bp);
    assert!(game.still_reading());
    game.run_remote_jobs(0);
    assert_eq!(game.take_remote_queries(), [[3, 3, 3]]);
    assert!(game.still_reading(), "回复没到");
    let reply = game.remote_quick(at, None);
    assert!(matches!(reply, QuickReply::Done { ref cmds, .. } if cmds.is_empty()));
    assert!(!game.still_reading());
    game.record_setting(0, &["faces:6".to_owned()]);

    // 一格在手边，一格在远处。
    let bp = game.build.blueprint.clone().unwrap();
    let near = game.queue_remote_paste(&bp, BlockPos::new(4, 3, 4), None);
    let far = game.queue_remote_paste(&bp, BlockPos::new(14, 3, 4), None);
    assert_eq!((near.0, far.0), (1, 1));
    game.run_remote_jobs(0);
    let mut sent = Vec::new();
    game.send_remote_edits(|pos, block, _| {
        sent.push((pos, block.to_owned()));
        std::num::NonZeroU64::new(1)
    });
    let placed = BlockPos::new(4, 3, 4);
    assert_eq!(sent, [(placed, "base:crusher".to_owned())]);

    // 放下后隔一会儿才问；还不认得就再问一次。
    assert!(game.take_remote_queries().is_empty());
    game.run_remote_jobs(SETTLE_MS);
    game.run_remote_jobs(0);
    assert_eq!(game.take_remote_queries(), [[4, 3, 4]]);
    game.remote_quick(placed, None);
    game.run_remote_jobs(SETTLE_MS);
    game.run_remote_jobs(0);
    assert_eq!(game.take_remote_queries(), [[4, 3, 4]]);
}
