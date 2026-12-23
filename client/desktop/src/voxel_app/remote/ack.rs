//! 命令确认的收尾：按命令的提示方式告诉玩家，再放行预测。

use crate::voxel_app::Play;
use mw_net::PredictionId;
use mw_play::Tell;
use mw_ui::i18n::tr;

impl Play {
    /// 服务端确认了一条命令。`placements` 是回执里的计数位：工厂的使用方块命令
    /// 把结果提示的编码放在这里，0 表示没有提示。
    pub(super) fn on_command_ack(&mut self, prediction: PredictionId, placements: u64) {
        match self.remote_inv.take_tell(prediction) {
            #[cfg(feature = "factory")]
            Tell::Use => {
                if let Some(key) = mw_play::use_notice_key(placements) {
                    self.push_notice(tr(key));
                }
            }
            Tell::VacuumCard => self.push_notice(tr("play.vacuum.toggled")),
            Tell::Slept => self.push_notice(tr("desk.net.slept")),
            // 服务端已让玩家复活：收起死亡画面，随后的入场事件带来落点。
            Tell::Respawn => {
                self.game.remote_respawned();
                self.overlay.on_respawn();
                self.sync_cursor();
            }
            _ => {
                let _ = placements;
            }
        }
        self.remote_inv.settle(prediction);
        self.game.await_remote_snapshot(prediction.0)
    }
}
