//! 机器界面与机器库之间的适配。
//!
//! 机器按物品计数存料，界面按格子显示。`MachineAdapter` 在打开界面时把库存摆成格子，
//! 界面操作结束后 `finish` 把差额写回机器。机器库的物品编号与物品注册表的 `ItemId`
//! 数值一致，两边都来自同一份注册表。
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

pub mod chest;
mod readout;
mod recipes;

pub use recipes::{recipe_pick, RecipeRow};

use std::cmp::Ordering;
use std::collections::BTreeMap;

use mw_items::{Inventory, ItemId, ItemRegistry, ItemStack};
use mw_machine::{Machine, MachineView, Status};
use mw_ui::machine::{GaugeKind, GaugeSpec, MachineModel, MachineSpec, SlotRole, SlotSpec, Tone};
use mw_ui::machine_recipe::RecipePick;
use mw_ui::machine_valve::ValveSetting;
use mw_ui::Rect;

/// 输入格和输出格的数量，各排成两行两列。
pub const IN_SLOTS: usize = 4;
pub const OUT_SLOTS: usize = 4;

/// 机器窗口的槽位与量表布局：左四格输入、右四格输出，中间进度条，左侧供电条。
pub fn layout(title: &str) -> MachineSpec {
    let slot = |col: usize, row: usize, base: f32, role| SlotSpec {
        x: base + col as f32 * 39.0,
        y: 6.0 + row as f32 * 39.0,
        role,
    };
    let mut slots = Vec::new();
    for i in 0..IN_SLOTS {
        slots.push(slot(i % 2, i / 2, 40.0, SlotRole::Input));
    }
    for i in 0..OUT_SLOTS {
        slots.push(slot(i % 2, i / 2, 232.0, SlotRole::Output));
    }
    MachineSpec {
        title: title.to_string(),
        height: 90.0,
        slots,
        gauges: vec![
            GaugeSpec {
                rect: Rect::new(136.0, 30.0, 80.0, 10.0),
                kind: GaugeKind::Progress,
                label: "进度".into(),
            },
            GaugeSpec {
                rect: Rect::new(10.0, 6.0, 12.0, 78.0),
                kind: GaugeKind::Energy,
                label: "供电".into(),
            },
        ],
    }
}

/// 窗口标题栏的状态文字：运转、等电或停摆的原因。
fn status_text(status: Status) -> String {
    use mw_machine::Block;
    match status {
        Status::Running => "运转中".into(),
        Status::Paused(_) => "等电：电网供不上".into(),
        Status::Idle(Block::NoOrder) => "待机：没有可做的配方".into(),
        Status::Idle(Block::TierTooLow) => "停摆：机器档位不够".into(),
        Status::Idle(Block::MissingInput(_)) => "待机：缺料".into(),
        Status::Idle(Block::OutputFull(_)) => "停摆：输出格已满，请取走产物".into(),
        Status::Idle(Block::SlotsBusy) => "忙碌：工位已占满".into(),
        Status::Idle(Block::MissingFluid(_)) => "待机：缺流体".into(),
        Status::Idle(Block::FluidFull(_)) => "停摆：流体槽已满".into(),
        Status::Idle(Block::Unserved) => "停机：旁边缺配套的柜子".into(),
        Status::Idle(Block::Switched) => "停机：开关件信号不够".into(),
    }
}

/// 一次界面会话内借用机器。`finish` 之前不要推进机器。
pub struct MachineAdapter<'a> {
    machine: &'a mut Machine,
    spec: MachineSpec,
    slots: Inventory,
    /// 摆进格子的数量。机器里放不下格子的部分不在其中，也就不会被误取走。
    shown_in: BTreeMap<u32, u32>,
    shown_out: BTreeMap<u32, u32>,
    /// 配方按钮的选项与本次窗口里点出的选择。
    pick: Option<RecipePick>,
    chosen: Option<Option<u32>>,
    /// 进汽阀按钮的设定与本次窗口里点出的进汽量。
    valve: Option<ValveSetting>,
    valve_set: Option<u64>,
    /// 宿主给出的状态行。
    note: Option<String>,
}

/// 把物品摆进 `range` 内的格子，每格不超过堆叠上限；返回实际摆入的数量。放不下的部分丢弃。
pub fn fill(
    reg: &ItemRegistry,
    slots: &mut Inventory,
    range: std::ops::Range<usize>,
    items: Vec<(u32, u32)>,
) -> BTreeMap<u32, u32> {
    let mut shown = BTreeMap::new();
    let mut cell = range.clone();
    for (id, mut left) in items {
        let item = ItemId(id);
        if id as usize >= reg.len() {
            continue;
        }
        while left > 0 {
            let Some(i) = cell.next() else { return shown };
            let n = left.min(reg.max_stack(item));
            slots.set(i, Some(ItemStack::new(item, n)));
            *shown.entry(id).or_insert(0) += n;
            left -= n;
        }
    }
    shown
}

/// 统计 `range` 内各物品的总件数。
pub fn totals(slots: &Inventory, range: std::ops::Range<usize>) -> BTreeMap<u32, u32> {
    let mut t = BTreeMap::new();
    for s in range.filter_map(|i| slots.get(i)) {
        *t.entry(s.item.0).or_insert(0) += s.count;
    }
    t
}

impl<'a> MachineAdapter<'a> {
    pub fn new(machine: &'a mut Machine, reg: &ItemRegistry, title: &str) -> Self {
        let mut slots = Inventory::new(IN_SLOTS + OUT_SLOTS);
        let shown_in = fill(reg, &mut slots, 0..IN_SLOTS, machine.input.items());
        let shown_out = fill(
            reg,
            &mut slots,
            IN_SLOTS..IN_SLOTS + OUT_SLOTS,
            machine.output.items(),
        );
        Self {
            machine,
            spec: layout(title),
            slots,
            shown_in,
            shown_out,
            pick: None,
            chosen: None,
            valve: None,
            valve_set: None,
            note: None,
        }
    }

    /// 给窗口加上配方按钮。
    pub fn with_recipes(mut self, pick: Option<RecipePick>) -> Self {
        self.pick = pick;
        self
    }

    /// 用宿主给出的状态行（带缺哪种料、差多少）代替默认的简短状态。
    pub fn with_status(mut self, status: Option<String>) -> Self {
        self.note = status;
        self
    }

    /// 给窗口加上进汽阀按钮（大型汽轮机的控制器）。
    pub fn with_valve(mut self, valve: Option<ValveSetting>) -> Self {
        self.valve = valve;
        self
    }

    /// 玩家在窗口里点出的进汽量（毫升/秒）；没点过为 `None`。
    pub fn valve_set(&self) -> Option<u64> {
        self.valve_set
    }

    /// 玩家在窗口里点出的配方选择：没点过为 `None`，点到自动为 `Some(None)`。
    pub fn chosen(&self) -> Option<Option<u32>> {
        self.chosen
    }

    /// 把界面里的变化写回机器，返回机器放不下、应退还给玩家的物品。
    pub fn finish(self) -> Vec<ItemStack> {
        let mut refund = Vec::new();
        let now = totals(&self.slots, 0..IN_SLOTS);
        for id in now
            .keys()
            .chain(self.shown_in.keys())
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
        {
            let (a, b) = (
                now.get(&id).copied().unwrap_or(0),
                self.shown_in.get(&id).copied().unwrap_or(0),
            );
            match a.cmp(&b) {
                Ordering::Greater => {
                    let taken = self.machine.input.insert(id, a - b);
                    if taken < a - b {
                        refund.push(ItemStack::new(ItemId(id), a - b - taken));
                    }
                }
                Ordering::Less => {
                    self.machine.input.extract(id, b - a);
                }
                Ordering::Equal => {}
            }
        }
        let now = totals(&self.slots, IN_SLOTS..IN_SLOTS + OUT_SLOTS);
        for (&id, &before) in &self.shown_out {
            let after = now.get(&id).copied().unwrap_or(0);
            self.machine
                .output
                .extract(id, before.saturating_sub(after));
        }
        refund
    }
}

impl MachineModel for MachineAdapter<'_> {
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
        let batches = self.machine.batches();
        match index {
            0 => batches
                .first()
                .map_or((0, 1), |b| (b.progress_ms, b.duration_ms.max(1))),
            // 供电：有批次在跑时看电网给了多少。电网按需供电，没有存量，
            // 所以满格表示需求全部满足，空格表示批次在等电。
            1 => {
                let demand: u64 = batches.iter().map(|b| b.power).sum();
                match self.machine.status() {
                    Status::Running => (demand, demand.max(1)),
                    _ => (0, demand.max(1)),
                }
            }
            _ => (0, 1),
        }
    }

    fn status(&self) -> Option<String> {
        self.note
            .clone()
            .or_else(|| Some(status_text(self.machine.status())))
    }

    fn tone(&self) -> Tone {
        readout::tone(self.machine.status())
    }

    fn readout(&self) -> Option<String> {
        let batches = self.machine.batches();
        Some(readout::line(batches.first(), self.pick.as_ref()))
    }

    fn accepts(&self, slot: usize, item: ItemId) -> bool {
        slot < IN_SLOTS && self.machine.input.space(item.0) > 0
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
