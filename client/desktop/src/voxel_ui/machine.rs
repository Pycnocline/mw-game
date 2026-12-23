//! 工厂机器窗口接线：仅在启用 `factory` 特性时依赖 `mw-machine-ui`。

mod adapter;
mod generator;
mod meter;
mod remote;
mod storage;

pub use remote::MachineCmd;
pub(super) use remote::RemoteMachine;
pub(super) use remote::{KIND_CONFIGURE, KIND_INSERT, KIND_TAKE};

use super::{title, VoxelUi};
use mw_items::ItemId;
use mw_machine_ui::{recipe_pick, MachineAdapter};
use mw_play::VoxelGame;
use mw_ui::machine_valve::ValveSetting;
use mw_ui::UiAction;
use mw_world::BlockPos;

impl VoxelUi {
    pub(super) fn open_machine(&mut self, game: &mut VoxelGame, pos: BlockPos) {
        if game.is_dock(pos) {
            return self.open_site(game, pos);
        }
        if self.open_generator(game, pos)
            || self.open_meter(game, pos)
            || self.open_storage(game, pos)
        {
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
        if game.readout_window(pos).is_some() {
            return self.run_meter(game, ctx, raw, extra, pos);
        }
        if game.industry().is_some_and(|i| i.is_generator(pos)) {
            return self.run_generator(game, ctx, raw, extra, pos);
        }
        if game
            .industry()
            .is_some_and(|i| i.storage_status(pos).is_some())
        {
            return self.run_storage(game, ctx, raw, extra, pos);
        }
        let name = title(game, pos);
        let valve = game
            .turbine_valve(pos)
            .map(|(now, default, max)| ValveSetting { now, default, max });
        let status = game.machine_status(pos, self.ui.items());
        let ui = &mut self.ui;
        let mut valve_set = None;
        let ran = game.industry().and_then(|ind| {
            // 配方先取出来：机器被借走之后就不能再查工场的配方表。
            let rows: Vec<_> = ind
                .shop
                .recipes_at(pos)
                .into_iter()
                .map(|r| {
                    let ids = |v: &[(u32, u32)]| v.iter().map(|&(i, n)| (ItemId(i), n)).collect();
                    (r.id, ids(&r.inputs), ids(&r.outputs))
                })
                .collect();
            let current = ind.read_machine(pos, |m| m.recipe_choice()).flatten();
            let pick = recipe_pick(ui.items(), rows, current);
            let ran = ind.with_machine(pos, |m| {
                let mut adapter = MachineAdapter::new(m, ui.items(), &name)
                    .with_recipes(pick)
                    .with_valve(valve)
                    .with_status(status);
                let input = raw.take().unwrap_or_default();
                let full = ctx.run_ui(input, |root| {
                    let c = root.ctx();
                    ui.run_with(c, Some(&mut adapter));
                    extra(c);
                });
                let chosen = adapter.chosen();
                let set = adapter.valve_set();
                (full, adapter.finish(), chosen, set)
            });
            let (full, refund, chosen, set) = ran?;
            valve_set = set;
            if let Some(choice) = chosen {
                // 指定配方会取消当前订单；这台机器做不了的配方被拒，窗口下一帧仍按机器现状显示。
                let _ = ind.set_machine_recipe(pos, choice);
            }
            Some((full, refund))
        });
        if let Some(ml_s) = valve_set {
            game.set_turbine_valve(pos, ml_s);
        }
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
