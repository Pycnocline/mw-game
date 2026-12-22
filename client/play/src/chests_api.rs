//! 底座箱子接口：无论是否启用工厂或库网玩法包，普通箱子均可读写并持久保存。

use crate::base_state::CHESTS_ID;
use crate::chests::{Chests, SharedChest};
use crate::game::VoxelGame;
use mw_world::BlockPos;

impl VoxelGame {
    /// 只有放置者可见授权名单。按需借用当前格，窗口展开期间无需逐帧复制。
    pub fn lock_window(&self, pos: BlockPos) -> Option<&crate::LockWindow> {
        self.locks()
            .get([pos.x, pos.y, pos.z])
            .filter(|a| a.owner() == crate::actions::LOCAL_PLAYER)
            .map(AsRef::as_ref)
    }

    pub(crate) fn allowed(&self, pos: BlockPos) -> bool {
        self.locks()
            .allows([pos.x, pos.y, pos.z], crate::actions::LOCAL_PLAYER)
    }

    /// 容器归属与锁。
    pub(crate) fn locks(&self) -> &mw_mod_containers::Locks {
        &self.dim.simulation.state().base.locks
    }

    /// 只读访问底座箱子表。
    pub fn chests(&self) -> &Chests {
        &self.dim.simulation.state().base.chests
    }

    /// 取得指定位置箱子的共享句柄；方块不是箱子或箱子模块停用时返回 `None`。
    pub fn chest_at(&mut self, pos: BlockPos) -> Option<SharedChest> {
        if let Some(life) = &self.remote_life {
            let (at, block, shared) = life.chest.as_ref()?;
            return (*at == pos && self.window_block(pos) == Some(*block)).then(|| shared.clone());
        }
        if !self.allowed(pos) {
            return None;
        }
        self.dim
            .simulation
            .edit(CHESTS_ID)?
            .base
            .chests
            .chest_at(self.dim.streamer.world(), pos)
    }

    /// 给指定位置的抽屉柜装一个加深件，成功返回真（由调用方扣手持物品）。
    pub fn install_depth_kit(&mut self, pos: BlockPos) -> bool {
        let Some(shared) = self.chest_at(pos) else {
            return false;
        };
        self.chests()
            .install_depth_kit(self.dim.streamer.world(), pos, &shared)
    }
}
