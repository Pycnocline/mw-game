//! 联机换维：权威端推进了 `dim_epoch`，本端旧维度的区块、生物、掉落和预测全部作废。

use crate::VoxelGame;
use mw_worldgen::dimension::DimensionId;

impl VoxelGame {
    /// 玩家被权威端换到 `dim`（或在同一维度里推进了代次）。丢弃旧维度的区块流式状态与渲染网格，
    /// 清空远端生物、掉落与环境修订、未核对的编辑预测，并让活动维度标识跟随 `dim`，
    /// 小地图与路标据此换到新维度那一份。随后的 `apply_remote_spawn` 安装新落点并等待碰撞区块。
    pub fn enter_remote_dimension(&mut self, dim: &DimensionId) {
        let Some(edits) = self.remote_edits.as_mut() else {
            return;
        };
        edits.clear_scene();
        self.reset_remote_life();
        if dim != self.dims.active() {
            self.drop_selection();
        }
        for pos in self.loaded_chunks() {
            self.dim.streamer.revoke(pos);
        }
        self.forget_remote_decks();
        self.dims.relabel_active(dim.clone());
    }
}
