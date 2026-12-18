//! 移动玩家：截图、测试和命令把玩家放到指定位置。

use crate::VoxelGame;
use mw_player::Player;

impl VoxelGame {
    /// 玩家的可变引用，用来改位置和视角。
    pub fn player_mut(&mut self) -> &mut Player {
        &mut self.player
    }
}

impl VoxelGame {
    /// 手里的方块能不能放在这次右键的目标格：花草、作物这类需要支撑的方块，下方得是整格实心方块。
    pub(crate) fn can_stand(&self, action: Option<mw_player::UseAction>, block: mw_world::BlockId) -> bool {
        let Some(mw_player::UseAction::Place(c)) = action else {
            return true;
        };
        mw_world::can_stand(
            self.streamer.world(),
            &*self.registry,
            mw_world::BlockPos::new(c.x, c.y, c.z),
            block,
        )
    }
}
