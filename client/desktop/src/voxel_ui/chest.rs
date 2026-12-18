//! 箱子窗口：右键箱子打开，帧里借出箱子存储，帧末把变化写回。

use super::{title, VoxelUi};
use mw_machine_ui::chest::ChestAdapter;
use mw_play::{FrameOutput, VoxelGame};
use mw_ui::UiAction;
use mw_world::BlockPos;

impl VoxelUi {
    /// 本帧右键了箱子就开箱子窗口，右键了工作台就开三乘三合成窗口。
    pub(super) fn open_chest_or_bench(&mut self, game: &mut VoxelGame, out: &mut FrameOutput) {
        if let Some(pos) = out.chest.take() {
            self.open_chest(game, pos);
        }
        if out.bench {
            self.ui.ui.open_inventory(true);
            self.ui.notify(UiAction::Opened);
        }
    }

    pub(super) fn open_chest(&mut self, game: &mut VoxelGame, pos: BlockPos) {
        let Some(shared) = game.chest_at(pos) else {
            return;
        };
        let name = title(game, pos);
        let capacity = self.ui.player.inv.len();
        let mut chest = shared.write().unwrap_or_else(|e| e.into_inner());
        self.ui
            .ui
            .open_machine(&ChestAdapter::new(&mut chest, &name), capacity);
        self.chest = Some(pos);
        self.ui.notify(UiAction::Opened);
    }

    /// 箱子窗口开着时画这一帧；没开着返回 `None`，由调用方走别的路径。
    pub(super) fn run_chest(
        &mut self,
        game: &mut VoxelGame,
        ctx: &egui::Context,
        raw: &mut Option<egui::RawInput>,
        extra: &dyn Fn(&egui::Context),
    ) -> Option<egui::FullOutput> {
        let pos = self.chest.filter(|_| self.ui.machine_open())?;
        let name = title(game, pos);
        let Some(shared) = game.chest_at(pos) else {
            // 窗口开着时箱子被拆了。
            self.chest = None;
            self.ui.ui.close();
            self.ui.notify(UiAction::Closed);
            return None;
        };
        let ui = &mut self.ui;
        let mut chest = shared.write().unwrap_or_else(|e| e.into_inner());
        let mut adapter = ChestAdapter::new(&mut chest, &name);
        let full = ctx.run(raw.take().unwrap_or_default(), |c| {
            ui.run_with(c, Some(&mut adapter));
            extra(c);
        });
        let refund = adapter.finish();
        ui.with_survival(|s| s.give_all(refund));
        Some(full)
    }
}
