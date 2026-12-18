//! 游戏会话对外的箱子入口：箱子窗口和管线从这里拿到同一份存储。

use crate::containers::Containers;
use crate::game::VoxelGame;
use crate::tanks::Cell;
use mw_logistics::client::Shared;
use mw_logistics::store::{Chest, Tank};
use mw_world::BlockPos;

impl VoxelGame {
    /// 箱子的持有者。
    pub fn containers(&self) -> &Containers {
        &self.simulation.state().containers
    }

    /// 这一格箱子的共享存储；方块不是箱子时为 `None`。
    /// 句柄和窗口用的是同一份，管线端点可以直接持有它。
    pub fn chest_at(&mut self, pos: BlockPos) -> Option<Shared<Chest>> {
        self.simulation
            .edit(mw_mod_logistics::LOGISTICS_ID)
            .expect("模块已安装")
            .containers
            .chest_at(self.streamer.world(), pos)
    }

    /// 这一格储罐的共享存储；方块不是储罐时为 `None`。
    pub fn tank_at(&mut self, pos: BlockPos) -> Option<Shared<Tank>> {
        self.simulation
            .edit(mw_mod_logistics::LOGISTICS_ID)
            .expect("模块已安装")
            .containers
            .tanks()
            .tank_at(self.streamer.world(), pos)
    }

    /// 包含这一格的竖向连罐，自下而上，每格带自己的液体和容量。
    pub fn tank_column(&mut self, pos: BlockPos) -> Vec<Cell> {
        self.simulation
            .edit(mw_mod_logistics::LOGISTICS_ID)
            .expect("模块已安装")
            .containers
            .tanks()
            .column_at(self.streamer.world(), pos)
    }
}
