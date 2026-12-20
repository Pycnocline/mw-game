//! 玩家记录与界面之间：开档还原，保存前暂存。

use crate::{gameui::GameUi, storage};
use mw_play::{PlayerLoadError, PlayerRecord, RecordSource, VoxelGame};

use super::VoxelUi;
use mw_ui::i18n::{tr, tr_args};

/// 从游戏开档读到的记录还原背包与模式，返回要给玩家看的告警。
/// 记录里缺物品或域内容损坏时拒开；旧文件损坏时隔离原件并从空背包开始。
pub(super) fn restore_player(ui: &mut GameUi, game: &VoxelGame) -> Result<Option<String>, String> {
    let loaded = game.player_record();
    let Some(text) = &loaded.record.player else {
        return Ok(None);
    };
    let err = match ui.restore(text) {
        Ok(()) => return Ok(None),
        Err(PlayerLoadError::MissingItem(key)) => {
            return Err(tr_args(
                "desk.storage.player_missing_item",
                &[("item", &key)],
            ))
        }
        Err(PlayerLoadError::Corrupt(e)) => e,
        Err(PlayerLoadError::MissingField(name)) => {
            tr_args("desk.mode.missing_field", &[("name", &name)])
        }
        Err(PlayerLoadError::UnknownMode) => tr("desk.mode.unknown_mode"),
    };
    match &loaded.source {
        RecordSource::Legacy(dir) => storage::quarantine_corrupt_player(dir, &err).map(Some),
        _ => Err(tr_args(
            "desk.storage.player_read_failed",
            &[("error", &err)],
        )),
    }
}

impl VoxelUi {
    /// 把背包、模式、体征和饮食暂存给游戏，随下一次 `VoxelGame::save` 同代写入。
    pub fn stage(&self, game: &mut VoxelGame) {
        game.stage_player_record(&PlayerRecord {
            player: Some(self.ui.snapshot()),
            vitals: Some(game.vitals_text()),
            diet: Some(game.hunger_text()),
        });
    }
}
