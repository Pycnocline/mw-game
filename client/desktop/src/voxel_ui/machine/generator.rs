//! 发电机燃料窗口：一个燃料格加油箱量表。放进去的燃料立刻倒进油箱，装不下的退还。

use crate::voxel_ui::{title, VoxelUi};
use mw_items::{Inventory, ItemId, ItemStack};
use mw_play::{GeneratorFuel, VoxelGame};
use mw_ui::i18n::tr;
use mw_ui::machine::{GaugeKind, GaugeSpec, MachineModel, MachineSpec, SlotRole, SlotSpec};
use mw_ui::{Rect, UiAction};
use mw_world::BlockPos;

pub(super) fn layout(title: &str) -> MachineSpec {
    MachineSpec {
        title: title.to_string(),
        height: 98.0,
        slots: vec![SlotSpec {
            x: 63.0,
            y: 31.0,
            role: SlotRole::Fuel,
        }],
        gauges: vec![GaugeSpec {
            rect: Rect::new(16.0, 8.0, 12.0, 78.0),
            kind: GaugeKind::Energy,
            label: tr("desk.vui.furnace_fuel"),
        }],
    }
}

struct GeneratorAdapter {
    /// 能烧的物品。
    fuels: Vec<ItemId>,
    tank: GeneratorFuel,
    spec: MachineSpec,
    slots: Inventory,
}

impl GeneratorAdapter {
    fn new(game: &VoxelGame, tank: GeneratorFuel, title: &str) -> Self {
        let fuels = tank
            .fuel_keys
            .iter()
            .filter_map(|k| game.items().id(k))
            .collect();
        Self {
            fuels,
            tank,
            spec: layout(title),
            slots: Inventory::new(1),
        }
    }
}

impl MachineModel for GeneratorAdapter {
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
        (self.tank.fuel, self.tank.cap.max(1))
    }
    fn accepts(&self, _slot: usize, item: ItemId) -> bool {
        self.fuels.contains(&item)
    }
}

impl VoxelUi {
    /// 右键发电机：油箱窗口。借用 `machine` 字段记位置，帧循环里由 [`Self::run_generator`] 接手。
    pub(super) fn open_generator(&mut self, game: &mut VoxelGame, pos: BlockPos) -> bool {
        let Some(tank) = game.industry().and_then(|i| i.generator_fuel(pos)) else {
            return false;
        };
        let name = title(game, pos);
        let capacity = self.ui.player().inv.len();
        let adapter = GeneratorAdapter::new(game, tank, &name);
        self.ui.ui.open_machine(&adapter, capacity);
        self.machine = Some(pos);
        self.ui.notify(UiAction::Opened);
        true
    }

    /// 画一帧发电机窗口，把格子里的燃料倒进油箱。发电机被拆则关窗并返回 `None`。
    pub(super) fn run_generator(
        &mut self,
        game: &mut VoxelGame,
        ctx: &egui::Context,
        raw: &mut Option<egui::RawInput>,
        extra: &dyn Fn(&egui::Context),
        pos: BlockPos,
    ) -> Option<egui::FullOutput> {
        let name = title(game, pos);
        let Some(tank) = game.industry().and_then(|i| i.generator_fuel(pos)) else {
            self.machine = None;
            self.ui.ui.close();
            self.ui.notify(UiAction::Closed);
            return None;
        };
        let ui = &mut self.ui;
        let mut adapter = GeneratorAdapter::new(game, tank, &name);
        let full = ctx.run_ui(raw.take().unwrap_or_default(), |root| {
            let c = root.ctx();
            ui.run_with(c, Some(&mut adapter));
            extra(c);
        });
        let mut refund = Vec::new();
        if let Some(s) = adapter.slots.get(0) {
            let key = game.items().get(s.item).key.clone();
            let taken = game
                .industry()
                .map_or(0, |i| i.add_fuel(pos, &key, s.count));
            if taken < s.count {
                refund.push(ItemStack::new(s.item, s.count - taken));
            }
        }
        self.ui.with_survival(|s| s.give_all(refund));
        Some(full)
    }
}
