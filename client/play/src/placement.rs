//! 移动玩家：截图、测试和命令把玩家放到指定位置。

use crate::VoxelGame;
use mw_player::Player;

impl VoxelGame {
    /// 玩家的可变引用，用来改位置和视角。
    pub fn player_mut(&mut self) -> &mut Player {
        &mut self.player
    }
}
