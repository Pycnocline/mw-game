//! 箱子窗口：直接把底座的 `mw_play::Chest` 适配为 `mw_ui::machine::MachineModel`，
//! 不依赖 `mw-machine-ui` 或工厂玩法包。

use super::{title, VoxelUi};
use mw_items::{Inventory, ItemId, ItemStack};
use mw_play::{Chest, ChestStack, FrameOutput, VoxelGame};
use mw_ui::machine::{MachineModel, MachineSpec, SlotRole, SlotSpec};
use mw_ui::UiAction;
use mw_world::BlockPos;

const CHEST_COLS: usize = 9;

fn layout(title: &str, slots: usize) -> MachineSpec {
    let rows = slots.div_ceil(CHEST_COLS);
    MachineSpec {
        title: title.to_string(),
        height: rows as f32 * 39.0,
        slots: (0..slots)
            .map(|i| SlotSpec {
                x: (i % CHEST_COLS) as f32 * 39.0,
                y: (i / CHEST_COLS) as f32 * 39.0,
                role: SlotRole::Input,
            })
            .collect(),
        gauges: Vec::new(),
    }
}

struct ChestAdapter<'a> {
    chest: &'a mut Chest,
    spec: MachineSpec,
    slots: Inventory,
}

impl<'a> ChestAdapter<'a> {
    fn new(chest: &'a mut Chest, title: &str) -> Self {
        let n = chest.slots().len();
        let mut slots = Inventory::new(n);
        for (i, s) in chest.slots().iter().enumerate() {
            slots.set(i, s.map(|s| ItemStack::new(ItemId(s.item), s.count)));
        }
        Self {
            chest,
            spec: layout(title, n),
            slots,
        }
    }

    fn finish(self) -> Vec<ItemStack> {
        let mut refund = Vec::new();
        for i in 0..self.slots.len() {
            let stack = self.slots.get(i).map(|s| ChestStack {
                item: s.item.0,
                count: s.count,
            });
            if let Some(left) = self.chest.set_slot(i, stack) {
                refund.push(ItemStack::new(ItemId(left.item), left.count));
            }
        }
        refund
    }
}

impl MachineModel for ChestAdapter<'_> {
    fn spec(&self) -> &MachineSpec {
        &self.spec
    }

    fn inv(&self) -> &Inventory {
        &self.slots
    }

    fn inv_mut(&mut self) -> &mut Inventory {
        &mut self.slots
    }

    fn gauge(&self, _index: usize) -> (u64, u64) {
        (0, 1)
    }

    fn sortable(&self) -> bool {
        true
    }
}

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
