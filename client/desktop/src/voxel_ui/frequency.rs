//! 同频袋与同频箱按同一设置命令提交，不在界面预测电量、容量或转移结果。
use super::machine::{MachineCmd, KIND_CONFIGURE};
use super::VoxelUi;
use mw_items::ItemStack;
use mw_play::{FrequencyWindow, VoxelGame};
use mw_ui::{frequency::FrequencyView, Screen, UiAction};
use mw_world::BlockPos;

impl VoxelUi {
    pub(super) fn show_frequency(&mut self, pos: BlockPos, w: FrequencyWindow, open: bool) {
        let stock = w.stock.map(|entries| {
            entries
                .into_iter()
                .filter_map(|(key, n)| self.ui.items().id(&key).map(|id| ItemStack::new(id, n)))
                .collect()
        });
        self.ui.ui.show_frequency(FrequencyView {
            pos: [pos.x, pos.y, pos.z],
            code: w.code,
            charge: w.charge,
            paired: w.paired,
            stock,
        });
        if open {
            self.ui.notify(UiAction::Opened);
        }
    }

    pub(super) fn local_frequency(&mut self, game: &VoxelGame, pos: BlockPos, open: bool) {
        if let Some(w) = game.frequency_window(pos, self.ui.items(), self.ui.player().held()) {
            self.show_frequency(pos, w, open);
        } else if !open {
            self.ui.ui.close();
            self.ui.notify(UiAction::Closed);
        }
    }

    pub(super) fn frequency_pos(&self) -> Option<BlockPos> {
        let Screen::Frequency(s) = &self.ui.ui.screen else {
            return None;
        };
        let [x, y, z] = s.target();
        Some(BlockPos::new(x, y, z))
    }

    /// 关闭窗口时也要撤回手持授权。联机等命令落定后由窗口刷新路径重新查询。
    pub(crate) fn apply_frequency(
        &mut self,
        game: &mut VoxelGame,
        pos: [i32; 3],
        spec: String,
    ) -> bool {
        if self.local.online {
            self.local.machine_cmds.push(MachineCmd {
                pos,
                kind: KIND_CONFIGURE,
                item: spec,
                count: 1,
            });
            return true;
        }
        let p = BlockPos::new(pos[0], pos[1], pos[2]);
        let ok = self
            .ui
            .with_survival(|s| game.configure_held(s, p, &spec))
            .is_ok();
        if self.frequency_pos() == Some(p) {
            self.local_frequency(game, p, false);
        }
        ok
    }
}
