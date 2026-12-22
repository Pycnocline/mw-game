//! 储能柜的窗口：充放电状态、电量条和读数。只读，只有单机能开。

use crate::voxel_ui::{title, VoxelUi};
use mw_items::Inventory;
use mw_play::VoxelGame;
use mw_ui::i18n::{tr, tr_args};
use mw_ui::machine::{GaugeKind, GaugeSpec, MachineModel, MachineSpec, Tone, ROW_HEIGHT};
use mw_ui::{Rect, UiAction};
use mw_world::BlockPos;

/// 一次读到的电量与流向，能量单位为毫单位，功率为单位每秒。
#[derive(Clone, Copy, Debug, Default)]
struct Reading {
    stored: u64,
    capacity: u64,
    charge: u64,
    discharge: u64,
    leak: u64,
    /// 按现在的速度充满或放空还要多久。
    eta_ms: Option<u64>,
}

struct StorageAdapter {
    spec: MachineSpec,
    slots: Inventory,
    reading: Reading,
    rows: Vec<String>,
}

impl Reading {
    fn state(&self) -> (&'static str, Tone) {
        if self.charge > self.discharge {
            ("ui.machine.store_charging", Tone::Running)
        } else if self.discharge > self.charge {
            ("ui.machine.store_discharging", Tone::Running)
        } else if self.stored == 0 {
            ("ui.machine.store_empty", Tone::Waiting)
        } else if self.stored >= self.capacity {
            ("ui.machine.store_full", Tone::Quiet)
        } else {
            ("ui.machine.store_idle", Tone::Quiet)
        }
    }

    fn lines(&self) -> Vec<String> {
        let units = |milli: u64| (milli / 1000).to_string();
        let pct = (self.stored.saturating_mul(100) / self.capacity.max(1)).to_string();
        let (into, out) = (self.charge.to_string(), self.discharge.to_string());
        let mut lines = vec![
            tr_args(
                "play.power.stored",
                &[
                    ("stored", &units(self.stored)),
                    ("cap", &units(self.capacity)),
                    ("pct", &pct),
                ],
            ),
            tr_args("play.power.flow", &[("in", &into), ("out", &out)]),
        ];
        if self.leak > 0 {
            let leak = self.leak.to_string();
            lines.push(tr_args("ui.machine.store_leak", &[("n", &leak)]));
        }
        if let Some(ms) = self.eta_ms {
            let secs = ms.div_ceil(1000);
            let time = format!("{}:{:02}", secs / 60, secs % 60);
            let key = if self.charge > self.discharge {
                "ui.machine.store_eta_full"
            } else {
                "ui.machine.store_eta_empty"
            };
            lines.push(tr_args(key, &[("time", &time)]));
        }
        lines
    }
}

impl StorageAdapter {
    fn new(reading: Reading, title: &str) -> Self {
        // 行数固定留四行，数值变化时窗口不跳。
        let bar = 4.0 * ROW_HEIGHT + 4.0;
        Self {
            spec: MachineSpec {
                title: title.to_owned(),
                height: bar + 30.0,
                slots: Vec::new(),
                gauges: vec![GaugeSpec {
                    rect: Rect::new(0.0, bar, 348.0, 12.0),
                    kind: GaugeKind::Progress,
                    label: tr("ui.machine.store_gauge"),
                }],
            },
            slots: Inventory::new(0),
            rows: reading.lines(),
            reading,
        }
    }
}

impl MachineModel for StorageAdapter {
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
        (self.reading.stored, self.reading.capacity.max(1))
    }
    fn rows(&self) -> &[String] {
        &self.rows
    }
    fn status(&self) -> Option<String> {
        Some(tr(self.reading.state().0))
    }
    fn tone(&self) -> Tone {
        self.reading.state().1
    }
}

fn read(game: &mut VoxelGame, pos: BlockPos) -> Option<Reading> {
    let s = game.industry()?.storage_status(pos)?;
    Some(Reading {
        stored: s.stored,
        capacity: s.capacity,
        charge: s.charge_rate,
        discharge: s.discharge_rate,
        leak: s.leak,
        eta_ms: s.eta_ms,
    })
}

impl VoxelUi {
    /// 那一格是储能柜就开窗并返回 `true`。
    pub(super) fn open_storage(&mut self, game: &mut VoxelGame, pos: BlockPos) -> bool {
        let Some(reading) = read(game, pos) else {
            return false;
        };
        let adapter = StorageAdapter::new(reading, &title(game, pos));
        let capacity = self.ui.player().inv.len();
        self.ui.ui.open_machine(&adapter, capacity);
        self.machine = Some(pos);
        self.ui.notify(UiAction::Opened);
        true
    }

    /// 画一帧储能窗口；柜子被拆返回 `None`。
    pub(super) fn run_storage(
        &mut self,
        game: &mut VoxelGame,
        ctx: &egui::Context,
        raw: &mut Option<egui::RawInput>,
        extra: &dyn Fn(&egui::Context),
        pos: BlockPos,
    ) -> Option<egui::FullOutput> {
        let name = title(game, pos);
        let Some(reading) = read(game, pos) else {
            self.machine = None;
            self.ui.ui.close();
            self.ui.notify(UiAction::Closed);
            return None;
        };
        let mut adapter = StorageAdapter::new(reading, &name);
        let ui = &mut self.ui;
        Some(ctx.run_ui(raw.take().unwrap_or_default(), |root| {
            let c = root.ctx();
            ui.run_with(c, Some(&mut adapter));
            extra(c);
        }))
    }
}
