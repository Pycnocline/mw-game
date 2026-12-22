//! 联机机器窗口的适配：把服务端的 [`MachineWindow`] 摆成格子，并算出画完后的差额。

use super::generator::layout as generator_layout;
use mw_items::{Inventory, ItemId, ItemRegistry};
use mw_machine_ui::{fill, layout, recipe_pick, totals, IN_SLOTS, OUT_SLOTS};
use mw_play::window_text::{meter_lines, outage_lines, pumped_lines, status_text};
use mw_play::{MachineWindow, WindowState};
use mw_ui::i18n::{item_def_name, tr_args};
use mw_ui::machine::{MachineModel, MachineSpec, Tone, ROW_HEIGHT};
use mw_ui::machine_recipe::RecipePick;
use mw_ui::machine_valve::ValveSetting;
use std::collections::BTreeMap;

/// 一帧的差额，各为 (物品编号, 件数)。
#[derive(Default)]
pub(super) struct Deltas {
    /// 放入或加燃料。
    pub put: Vec<(u32, u32)>,
    /// 从输出口取走。
    pub took: Vec<(u32, u32)>,
    /// 从输入口取回。
    pub withdrawn: Vec<(u32, u32)>,
}

/// 窗口形态：普通机器、烧燃料的发电机、没有油箱的免费电源。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Shape {
    Machine,
    Fuel,
    Free,
}

pub(super) fn shape(win: &MachineWindow) -> Shape {
    // 计量表、断电记录仪和蓄能站没有格子，和免费电源一样只有读数。
    if readout_only(win) {
        return Shape::Free;
    }
    match &win.generator {
        None => Shape::Machine,
        Some(g) if g.free => Shape::Free,
        Some(_) => Shape::Fuel,
    }
}

fn readout_only(win: &MachineWindow) -> bool {
    win.meter.is_some() || win.outages.is_some() || win.pumped.is_some()
}

pub(super) struct Adapter {
    spec: MachineSpec,
    pub(super) slots: Inventory,
    pub(super) shape: Shape,
    fuels: Vec<ItemId>,
    status: String,
    tone: Tone,
    /// 只有加工机器有读数行。
    readout: Option<String>,
    /// 断电记录仪的逐条文字。
    rows: Vec<String>,
    gauges: [(u64, u64); 2],
    /// 摆进格子的输入与输出，用来算这一帧的差额。
    shown_in: BTreeMap<u32, u32>,
    shown_out: BTreeMap<u32, u32>,
    /// 配方按钮的选项与本次窗口里点出的选择。
    pick: Option<RecipePick>,
    pub(super) chosen: Option<Option<u32>>,
    /// 进汽阀按钮的设定与本次窗口里点出的进汽量。
    valve: Option<ValveSetting>,
    pub(super) valve_set: Option<u64>,
}

fn tone(win: &MachineWindow) -> Tone {
    match (win.state, win.reason) {
        _ if win.generator.is_some() || readout_only(win) => Tone::Quiet,
        (WindowState::Running, _) => Tone::Running,
        (WindowState::Paused, _) | (WindowState::Idle, 2 | 4 | 5) => Tone::Blocked,
        (WindowState::Idle, 6) => Tone::Quiet,
        (WindowState::Idle, _) => Tone::Waiting,
    }
}

fn readout(duration_ms: u64) -> String {
    if duration_ms == 0 {
        return mw_ui::i18n::tr("ui.machine.readout_idle");
    }
    let secs = format!("{:.1}", duration_ms as f64 / 1000.0);
    tr_args("ui.machine.readout_time", &[("secs", &secs)])
}

fn ids(items: &ItemRegistry, stacks: &[(String, u32)]) -> Vec<(u32, u32)> {
    stacks
        .iter()
        .filter_map(|(key, n)| Some((items.id(key)?.0, *n)))
        .collect()
}

impl Adapter {
    pub(super) fn new(items: &ItemRegistry, win: &MachineWindow, name: &str) -> Self {
        let shape = shape(win);
        let item_name = |key: &str| {
            items
                .id(key)
                .map_or_else(|| key.to_owned(), |id| item_def_name(items.get(id)))
        };
        // 进度条已经画出进度，状态行只说运转、停摆或闲置的原因。
        let mut status = status_text(win, &item_name);
        let mut slots = Inventory::new(IN_SLOTS + OUT_SLOTS);
        let mut lines = outage_lines(win);
        lines.extend(pumped_lines(win));
        lines.extend(meter_lines(win));
        let (spec, shown_in, shown_out, fuels, gauges) = match (shape, &win.generator) {
            _ if readout_only(win) => {
                let spec = MachineSpec {
                    title: name.to_owned(),
                    height: 24.0_f32.max(lines.len() as f32 * ROW_HEIGHT),
                    slots: Vec::new(),
                    gauges: Vec::new(),
                };
                (
                    spec,
                    BTreeMap::new(),
                    BTreeMap::new(),
                    Vec::new(),
                    [(0, 1); 2],
                )
            }
            (Shape::Machine, _) | (_, None) => {
                let shown_in = fill(items, &mut slots, 0..IN_SLOTS, ids(items, &win.inputs));
                let shown_out = fill(
                    items,
                    &mut slots,
                    IN_SLOTS..IN_SLOTS + OUT_SLOTS,
                    ids(items, &win.outputs),
                );
                let (cur, total) = win.progress;
                let power = u64::from(win.state == WindowState::Running);
                let gauges = [(cur, total.max(1)), (power, 1)];
                (layout(name), shown_in, shown_out, Vec::new(), gauges)
            }
            (Shape::Fuel, Some(g)) => {
                let fuels = g
                    .fuel_items
                    .iter()
                    .filter_map(|(k, _)| items.id(k))
                    .collect();
                let gauges = [(g.fuel.0, g.fuel.1.max(1)), (0, 1)];
                (
                    generator_layout(name),
                    BTreeMap::new(),
                    BTreeMap::new(),
                    fuels,
                    gauges,
                )
            }
            (Shape::Free, Some(g)) => {
                let spec = MachineSpec {
                    title: name.to_owned(),
                    height: 24.0,
                    slots: Vec::new(),
                    gauges: Vec::new(),
                };
                let gauges = [(g.output.0, g.output.1.max(1)), (0, 1)];
                (spec, BTreeMap::new(), BTreeMap::new(), Vec::new(), gauges)
            }
        };
        if let Some(g) = &win.generator {
            let (now, max) = (g.output.0.to_string(), g.output.1.to_string());
            status = format!(
                "{status}  {}",
                tr_args("play.factory.gen_output", &[("now", &now), ("max", &max)])
            );
        }
        let rows = win.recipes.iter().filter_map(|r| {
            let ids = |v: &[(String, u32)]| -> Option<Vec<_>> {
                v.iter().map(|(k, n)| Some((items.id(k)?, *n))).collect()
            };
            Some((r.id, ids(&r.inputs)?, ids(&r.outputs)?))
        });
        let pick = recipe_pick(items, rows, win.choice).filter(|_| shape == Shape::Machine);
        let valve = win
            .valve
            .map(|(now, default, max)| ValveSetting { now, default, max })
            .filter(|_| shape == Shape::Machine);
        Self {
            pick,
            chosen: None,
            valve,
            valve_set: None,
            spec,
            slots,
            shape,
            fuels,
            status,
            tone: tone(win),
            readout: (shape == Shape::Machine && !readout_only(win))
                .then(|| readout(win.progress.1)),
            rows: lines,
            gauges,
            shown_in,
            shown_out,
        }
    }

    /// 画完这一帧后与摆进去时相比的差额。
    pub(super) fn deltas(&self) -> Deltas {
        let diff = |now: BTreeMap<u32, u32>, was: &BTreeMap<u32, u32>, grew: bool| {
            let mut out = Vec::new();
            for (&id, &a) in &now {
                let b = was.get(&id).copied().unwrap_or(0);
                if grew && a > b {
                    out.push((id, a - b));
                } else if !grew && a < b {
                    out.push((id, b - a));
                }
            }
            for (&id, &b) in was {
                if !grew && !now.contains_key(&id) {
                    out.push((id, b));
                }
            }
            out
        };
        let input = match self.shape {
            Shape::Fuel => totals(&self.slots, 0..1),
            _ => totals(&self.slots, 0..IN_SLOTS),
        };
        let output = totals(&self.slots, IN_SLOTS..IN_SLOTS + OUT_SLOTS);
        Deltas {
            put: diff(input.clone(), &self.shown_in, true),
            // 油箱格只是中转，没有“存货”可取回。
            withdrawn: if self.shape == Shape::Machine {
                diff(input, &self.shown_in, false)
            } else {
                Vec::new()
            },
            took: diff(output, &self.shown_out, false),
        }
    }
}

impl MachineModel for Adapter {
    fn tone(&self) -> Tone {
        self.tone
    }

    fn readout(&self) -> Option<String> {
        self.readout.clone()
    }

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
        self.gauges.get(index).copied().unwrap_or((0, 1))
    }
    fn accepts(&self, slot: usize, item: ItemId) -> bool {
        match self.shape {
            Shape::Machine => slot < IN_SLOTS,
            Shape::Fuel => self.fuels.contains(&item),
            Shape::Free => false,
        }
    }
    fn rows(&self) -> &[String] {
        &self.rows
    }
    fn status(&self) -> Option<String> {
        Some(self.status.clone())
    }
    fn recipes(&self) -> Option<RecipePick> {
        let mut pick = self.pick.clone()?;
        if let Some(c) = self.chosen {
            pick.current = c;
        }
        Some(pick)
    }
    fn choose_recipe(&mut self, choice: Option<u32>) {
        self.chosen = Some(choice);
    }
    fn valve(&self) -> Option<ValveSetting> {
        let mut valve = self.valve?;
        if let Some(v) = self.valve_set {
            valve.now = v;
        }
        Some(valve)
    }
    fn set_valve(&mut self, ml_s: u64) {
        self.valve_set = Some(ml_s);
    }
}

#[cfg(test)]
mod tests;
