//! 联机右键交服务端裁决的两类：夜里靠着篝火过夜，远行的控制台与返航信标。

use super::tests::remote;
use super::RemoteCmd;
use crate::VoxelGame;
use glam::IVec3;
use mw_player::UseAction;
use mw_world::environment::TimeOfDay;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos};

fn press(p: BlockPos) -> Option<UseAction> {
    Some(UseAction::Use(IVec3::new(p.x, p.y, p.z)))
}

/// 联机时本机不能改时刻：先当作单机把钟拨好，再换回联机状态。
fn clock(game: &mut VoxelGame, time: TimeOfDay) {
    let life = game.remote_life.take();
    game.set_time_of_day(time);
    game.remote_life = life;
}

#[test]
fn right_click_on_a_campfire_asks_to_rest_only_at_night() {
    let mut game = remote();
    let fire = game.registry.lookup("base:campfire").unwrap();
    let at = BlockPos::new(5, 3, 3);
    let mut chunk = Chunk::default();
    chunk.set(at.local(), fire);
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), chunk);
    clock(&mut game, TimeOfDay::Noon);
    assert!(!game.pick_remote_use(press(at)));
    clock(&mut game, TimeOfDay::Midnight);
    assert!(game.pick_remote_use(press(at)));
    assert_eq!(
        game.remote_use_cmds(),
        [RemoteCmd::Sleep { bed: [5, 3, 3] }]
    );
}

#[cfg(feature = "factory")]
#[test]
fn right_click_on_voyage_blocks_is_sent_to_the_server() {
    use mw_voyage::capsule::{BEACON, CONSOLE, HULL};
    let mut game = remote();
    let at = BlockPos::new(5, 3, 3);
    let mut chunk = Chunk::default();
    let names = [CONSOLE, BEACON, mw_voyage::structures::CARGO_CONSOLE, HULL];
    for (i, name) in names.iter().enumerate() {
        let id = game.registry.lookup(name).unwrap();
        chunk.set(at.offset([i as i32, 0, 0]).local(), id);
    }
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), chunk);
    for i in 0..3 {
        assert!(game.pick_remote_use(press(at.offset([i, 0, 0]))));
    }
    assert!(
        !game.pick_remote_use(press(at.offset([3, 0, 0]))),
        "舱壁只是方块"
    );
    let sent = [5, 6, 7].map(|x| RemoteCmd::ToolUse { pos: [x, 3, 3] });
    assert_eq!(game.remote_use_cmds(), sent);
}
