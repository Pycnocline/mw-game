//! 游戏会话对外的箱子入口：箱子窗口和管线从这里拿到同一份存储。

use crate::containers::Containers;
use crate::game::VoxelGame;
use mw_logistics::client::Shared;
use mw_logistics::store::Chest;
use mw_world::BlockPos;

impl VoxelGame {
    /// 箱子的持有者。
    pub fn containers(&self) -> &Containers {
        &self.containers
    }

    /// 这一格箱子的共享存储；方块不是箱子时为 `None`。
    /// 句柄和窗口用的是同一份，管线端点可以直接持有它。
    pub fn chest_at(&mut self, pos: BlockPos) -> Option<Shared<Chest>> {
        self.containers.chest_at(self.streamer.world(), pos)
    }
}
