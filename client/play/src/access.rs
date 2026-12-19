//! 游戏局的只读入口和借出入口：界面、存档借用内部部件。

use crate::game::VoxelGame;
use crate::industry::Industry;
use crate::survival::Bindings;
use crate::vault::VaultNet;
use mw_player::Player;
use mw_stream::StreamStats;
use mw_world::{BlockAccess, BlockId, BlockPos, Registry};

impl VoxelGame {
    /// 世界里一格的方块，区块未加载时为 `None`。
    pub fn block(&self, p: BlockPos) -> Option<BlockId> {
        self.streamer.world().block(p)
    }

    /// 改一格方块。玩家挖放之外的写入（机器、命令等）走这里，和玩家编辑一样会存档。
    pub fn set_block(&mut self, p: BlockPos, id: BlockId) -> Option<BlockId> {
        self.streamer.world_mut().set_block(p, id)
    }

    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// 停用指定接线模块；保留状态并使后续访问按降级路径处理。
    pub fn disable_module(&mut self, id: &str) -> Result<(), String> {
        self.simulation.disable(id)
    }

    pub fn stats(&self) -> StreamStats {
        self.streamer.stats()
    }

    /// 方块与物品的对应，界面生成创造背包时用。
    pub fn bindings(&self) -> &Bindings {
        &self.bindings
    }

    /// 世界里的机器。界面、存档借它读写机器库存；模块停用时返回 `None`。
    pub fn industry(&mut self) -> Option<&mut Industry> {
        self.simulation
            .edit(mw_mod_machine::MACHINE_ID)
            .map(|p| &mut p.industry)
    }

    /// 世界里的库网。终端界面和盘架操作借它读写；模块停用时返回 `None`。
    pub fn vault(&mut self) -> Option<&mut VaultNet> {
        self.simulation
            .edit(mw_mod_vault::VAULT_ID)
            .map(|p| &mut p.vault)
    }

    pub fn player(&self) -> &Player {
        &self.player
    }
}
