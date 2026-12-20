//! 游戏驱动：传送、等待区块加载、按游戏时间推进。

use glam::Vec3;
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_world::BlockPos;
use std::time::{Duration, Instant};

/// 等一个区块流进来的上限。
const LOAD_LIMIT: Duration = Duration::from_secs(180);

/// 让玩家飞行：摔落、窒息不会在搭建中把玩家弄死（死亡会让右键失效）。
pub fn hover(game: &mut VoxelGame) {
    game.allow_flight(true);
    game.set_flying(true);
}

/// 把玩家传到 `at` 上方并等到那里的方块可读。
pub fn goto(game: &mut VoxelGame, at: BlockPos) -> Result<(), String> {
    game.teleport(Vec3::new(
        at.x as f32 + 0.5,
        at.y as f32 + 2.0,
        at.z as f32 + 0.5,
    ));
    let deadline = Instant::now() + LOAD_LIMIT;
    while game.block(at).is_none() {
        if Instant::now() > deadline {
            return Err(format!("区块迟迟未加载：{},{},{}", at.x, at.y, at.z));
        }
        game.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(Duration::from_millis(2));
    }
    Ok(())
}

/// 跑几帧，让放置事件被模拟吸收。
pub fn settle(game: &mut VoxelGame, frames: usize) {
    for _ in 0..frames {
        game.frame(&FrameInput::default(), 1. / 60.);
    }
}

/// 推进恰好 `ms` 游戏毫秒（不依赖帧数）。
pub fn advance_ms(game: &mut VoxelGame, ms: u64) {
    let target = game.base_snapshot().now_ms + ms;
    loop {
        let left = target.saturating_sub(game.base_snapshot().now_ms);
        if left == 0 {
            break;
        }
        let dt = if left >= 500 {
            0.5
        } else if left >= 100 {
            0.1
        } else {
            0.001
        };
        game.frame(&FrameInput::default(), dt);
    }
}
