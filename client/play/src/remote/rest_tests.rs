//! 联机时靠着篝火过夜：只有夜里右键才请求睡觉。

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
