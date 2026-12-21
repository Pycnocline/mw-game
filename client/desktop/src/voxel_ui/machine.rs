//! 工厂机器窗口接线：仅在启用 `factory` 特性时依赖 `mw-machine-ui`。

mod adapter;
mod generator;
mod remote;

pub(super) use remote::RemoteMachine;
pub use remote::{MachineCmd, KIND_TAKE};

use super::{title, VoxelUi};
use mw_machine_ui::MachineAdapter;
use mw_play::VoxelGame;
use mw_ui::UiAction;
use mw_world::BlockPos;

impl VoxelUi {
    pub(super) fn open_machine(&mut self, game: &mut VoxelGame, pos: BlockPos) {
        if self.open_generator(game, pos) {
            return;
        }
        let name = title(game, pos);
        let ui = &mut self.ui;
        let capacity = ui.player().inv.len();
        let shown = game.industry().and_then(|ind| {
            ind.with_machine(pos, |m| {
                let adapter = MachineAdapter::new(m, ui.items(), &name);
                ui.ui.open_machine(&adapter, capacity);
                adapter.finish()
            })
        });
        if shown.is_some() {
            self.machine = Some(pos);
            self.ui.notify(UiAction::Opened);
        }
    }

    pub(super) fn run_machine(
        &mut self,
        game: &mut VoxelGame,
        ctx: &egui::Context,
        raw: &mut Option<egui::RawInput>,
        extra: &dyn Fn(&egui::Context),
    ) -> Option<egui::FullOutput> {
        let pos = self.machine.filter(|_| self.ui.machine_open())?;
        if game.industry().is_some_and(|i| i.is_generator(pos)) {
            return self.run_generator(game, ctx, raw, extra, pos);
        }
        let name = title(game, pos);
        let ui = &mut self.ui;
        let ran = game.industry().and_then(|ind| {
            ind.with_machine(pos, |m| {
                let mut adapter = MachineAdapter::new(m, ui.items(), &name);
                let input = raw.take().unwrap_or_default();
                let full = ctx.run_ui(input, |root| {
                    let c = root.ctx();
                    ui.run_with(c, Some(&mut adapter));
                    extra(c);
                });
                (full, adapter.finish())
            })
        });
        match ran {
            Some((full, refund)) => {
                self.ui.with_survival(|s| s.give_all(refund));
                Some(full)
            }
            None => {
                // 机器在窗口开着时被拆了。
                self.machine = None;
                self.ui.ui.close();
                self.ui.notify(UiAction::Closed);
                None
            }
        }
    }
}
