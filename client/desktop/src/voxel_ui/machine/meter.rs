//! 单机的只读窗口（电网计量表、断电记录仪）：没有格子，内容和联机窗口用同一个适配器。

use super::adapter::Adapter;
use crate::voxel_ui::{title, VoxelUi};
use mw_play::VoxelGame;
use mw_ui::UiAction;
use mw_world::BlockPos;

impl VoxelUi {
    /// 那一格是计量表或断电记录仪就开窗并返回 `true`。
    pub(super) fn open_meter(&mut self, game: &VoxelGame, pos: BlockPos) -> bool {
        let Some(win) = game.readout_window(pos) else {
            return false;
        };
        let adapter = Adapter::new(self.ui.items(), &win, &title(game, pos));
        let capacity = self.ui.player().inv.len();
        self.ui.ui.open_machine(&adapter, capacity);
        self.machine = Some(pos);
        self.ui.notify(UiAction::Opened);
        true
    }

    pub(super) fn run_meter(
        &mut self,
        game: &VoxelGame,
        ctx: &egui::Context,
        raw: &mut Option<egui::RawInput>,
        extra: &dyn Fn(&egui::Context),
        pos: BlockPos,
    ) -> Option<egui::FullOutput> {
        let win = game.readout_window(pos)?;
        let mut adapter = Adapter::new(self.ui.items(), &win, &title(game, pos));
        let ui = &mut self.ui;
        Some(ctx.run_ui(raw.take().unwrap_or_default(), |root| {
            let c = root.ctx();
            ui.run_with(c, Some(&mut adapter));
            extra(c);
        }))
    }
}
