//! 游戏会话对外的储罐入口（工厂玩法包）。箱子入口见 `chests_api`。

use crate::game::VoxelGame;
use crate::tanks::Cell;
use mw_logistics::client::Shared;
use mw_logistics::store::Tank;
use mw_world::BlockPos;

impl VoxelGame {
    /// 这一格储罐的共享存储；方块不是储罐或工厂未启用时为 `None`。
    pub fn tank_at(&mut self, pos: BlockPos) -> Option<Shared<Tank>> {
        if !self.allowed(pos) {
            return None;
        }
        self.dim
            .simulation
            .edit(mw_mod_logistics::LOGISTICS_ID)?
            .factory
            .as_mut()?
            .tanks
            .tank_at(self.dim.streamer.world(), pos)
    }

    /// 包含这一格的竖向连罐，自下而上，每格带自己的液体和容量。
    /// 物流模块停用时返回空列表。
    pub fn tank_column(&mut self, pos: BlockPos) -> Vec<Cell> {
        let Some(state) = self.dim.simulation.edit(mw_mod_logistics::LOGISTICS_ID) else {
            return Vec::new();
        };
        let Some(factory) = state.factory.as_mut() else {
            return Vec::new();
        };
        let locks = &state.base.chests.locks;
        if !locks.allows([pos.x, pos.y, pos.z], crate::actions::LOCAL_PLAYER) {
            return vec![];
        }
        let mut cells = factory.tanks.column_at(self.dim.streamer.world(), pos);
        cells.retain(|c| locks.allows([c.pos.x, c.pos.y, c.pos.z], crate::actions::LOCAL_PLAYER));
        cells
    }
}
