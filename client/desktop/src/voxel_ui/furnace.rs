//! 底座燃料熔炉窗口：直接把 `mw_play::Furnace` 适配为 `mw_ui::machine::MachineModel`，
//! 不依赖 `mw-machine-ui` 或工厂玩法包。

use super::{title, VoxelUi};
use mw_items::{Inventory, ItemId, ItemRegistry, ItemStack};
use mw_play::{
    fuel_burn_ms, Furnace, FurnaceStack, VoxelGame, FURNACE_FUEL_SLOT, FURNACE_OUTPUT_SLOT,
    FURNACE_SLOTS,
};
use mw_ui::i18n::tr;
use mw_ui::machine::{GaugeKind, GaugeSpec, MachineModel, MachineSpec, SlotRole, SlotSpec};
use mw_ui::{Rect, UiAction};
use mw_world::BlockPos;

fn layout(title: &str) -> MachineSpec {
    MachineSpec {
        title: title.to_string(),
        height: 98.0,
        slots: vec![
            SlotSpec {
                x: 44.0,
                y: 8.0,
                role: SlotRole::Input,
            },
            SlotSpec {
                x: 83.0,
                y: 8.0,
                role: SlotRole::Input,
            },
            SlotSpec {
                x: 63.0,
                y: 54.0,
                role: SlotRole::Fuel,
            },
            SlotSpec {
                x: 214.0,
                y: 31.0,
                role: SlotRole::Output,
            },
        ],
        gauges: vec![
            GaugeSpec {
                rect: Rect::new(134.0, 42.0, 68.0, 10.0),
                kind: GaugeKind::Progress,
                label: tr("desk.vui.furnace_progress"),
            },
            GaugeSpec {
                rect: Rect::new(16.0, 8.0, 12.0, 78.0),
                kind: GaugeKind::Energy,
                label: tr("desk.vui.furnace_fuel"),
            },
        ],
    }
}

struct FurnaceAdapter<'a> {
    furnace: &'a mut Furnace,
    items: &'a ItemRegistry,
    spec: MachineSpec,
    slots: Inventory,
}

impl<'a> FurnaceAdapter<'a> {
    fn new(furnace: &'a mut Furnace, items: &'a ItemRegistry, title: &str) -> Self {
        let mut slots = Inventory::new(FURNACE_SLOTS);
        for i in 0..FURNACE_SLOTS {
            let s = furnace
                .slot(i)
                .map(|s| ItemStack::new(ItemId(s.item), s.count));
            slots.set(i, s);
        }
        Self {
            furnace,
            items,
            spec: layout(title),
            slots,
        }
    }

    fn finish(self) -> Vec<ItemStack> {
        let mut refund = Vec::new();
        for i in 0..FURNACE_SLOTS {
            let stack = self.slots.get(i).map(|s| FurnaceStack {
                item: s.item.0,
                count: s.count,
            });
            let limit = stack.map_or(64, |s| self.items.max_stack(ItemId(s.item)));
            if let Some(left) = self.furnace.set_slot(i, stack, limit) {
                refund.push(ItemStack::new(ItemId(left.item), left.count));
            }
        }
        refund
    }
}

impl MachineModel for FurnaceAdapter<'_> {
    fn spec(&self) -> &MachineSpec {
        &self.spec
    }

    fn inv(&self) -> &Inventory {
        &self.slots
    }

    fn inv_mut(&mut self) -> &mut Inventory {
        &mut self.slots
    }

    fn gauge(&self, index: usize) -> (u64, u64) {
        match index {
            0 => (self.furnace.progress_ms, self.furnace.duration_ms.max(1)),
            1 => (self.furnace.fuel_left_ms, self.furnace.fuel_max_ms.max(1)),
            _ => (0, 1),
        }
    }

    fn accepts(&self, slot: usize, item: ItemId) -> bool {
        match slot {
            0 | 1 => true,
            FURNACE_FUEL_SLOT => fuel_burn_ms(&self.items.get(item).key).is_some(),
            FURNACE_OUTPUT_SLOT => false,
            _ => false,
        }
    }
}

impl VoxelUi {
    pub(super) fn open_furnace(&mut self, game: &mut VoxelGame, pos: BlockPos) {
        let Some(shared) = game.furnace_at(pos) else {
            return;
        };
        let name = title(game, pos);
        let capacity = self.ui.player.inv.len();
        let items = game.items();
        let mut furnace = shared.write().unwrap_or_else(|e| e.into_inner());
        self.ui
            .ui
            .open_machine(&FurnaceAdapter::new(&mut furnace, items, &name), capacity);
        self.furnace = Some(pos);
        self.ui.notify(UiAction::Opened);
    }

    /// 熔炉窗口开着时画这一帧；没开着返回 `None`，由调用方走别的路径。
    pub(super) fn run_furnace(
        &mut self,
        game: &mut VoxelGame,
        ctx: &egui::Context,
        raw: &mut Option<egui::RawInput>,
        extra: &dyn Fn(&egui::Context),
    ) -> Option<egui::FullOutput> {
        let pos = self.furnace.filter(|_| self.ui.machine_open())?;
        let name = title(game, pos);
        let Some(shared) = game.furnace_at(pos) else {
            // 窗口开着时熔炉被拆了。
            self.furnace = None;
            self.ui.ui.close();
            self.ui.notify(UiAction::Closed);
            return None;
        };
        let ui = &mut self.ui;
        let items = game.items();
        let mut furnace = shared.write().unwrap_or_else(|e| e.into_inner());
        let mut adapter = FurnaceAdapter::new(&mut furnace, items, &name);
        let full = ctx.run(raw.take().unwrap_or_default(), |c| {
            ui.run_with(c, Some(&mut adapter));
            extra(c);
        });
        let refund = adapter.finish();
        ui.with_survival(|s| s.give_all(refund));
        Some(full)
    }
}
