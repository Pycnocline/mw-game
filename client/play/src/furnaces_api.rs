//! 底座熔炉接口：无论是否启用工厂或库网玩法包，熔炉均可读写并持久保存。

use crate::base_state::FURNACES_ID;
use crate::furnaces::{Furnaces, SharedFurnace};
use crate::game::VoxelGame;
use mw_world::BlockPos;

impl VoxelGame {
    /// 只读访问底座熔炉表。
    pub fn furnaces(&self) -> &Furnaces {
        &self.dim.simulation.state().base.furnaces
    }

    /// 取得指定位置熔炉的共享句柄；方块不是熔炉或熔炉模块停用时返回 `None`。
    pub fn furnace_at(&mut self, pos: BlockPos) -> Option<SharedFurnace> {
        self.dim
            .simulation
            .edit(FURNACES_ID)?
            .base
            .furnaces
            .furnace_at(self.dim.streamer.world(), pos)
    }
}
