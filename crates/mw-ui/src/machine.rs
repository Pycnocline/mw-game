//! 机器界面框架：设备实现 `MachineModel` 描述槽位和量表，界面负责布局与交互。

use mw_items::player::HOTBAR;
use mw_items::sort::sort_range;
use mw_items::{Inventory, ItemId, PlayerInv};

use crate::action::UiAction;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::inventory_layout::{machine_height, main_rows};
use crate::machine_ctx::Ctx;
use crate::machine_recipe::{self, RecipePick};
use crate::machine_status::BAR_SPACE;
use crate::machine_valve::ValveSetting;
use crate::slots::{Region, SlotEvent, SlotPanel, Target};
use crate::theme::*;
use crate::ui_audio::UiSound;
use crate::widgets::{grid_rects, grid_width};
use crate::Data;

pub use crate::machine_spec::{GaugeKind, GaugeSpec, MachineSpec, SlotRole, SlotSpec};
mod deposit;
mod draw;
use deposit::Deposit;

pub use crate::machine_status::Tone;

/// 只读文字行的行高（像素）。
pub const ROW_HEIGHT: f32 = 16.0;

/// 设备对界面的全部要求。槽位下标对应 `inv()` 的格下标。
pub trait MachineModel {
    fn spec(&self) -> &MachineSpec;
    fn inv(&self) -> &Inventory;
    fn inv_mut(&mut self) -> &mut Inventory;
    /// 第 i 个量表的 (当前值, 上限)。
    fn gauge(&self, index: usize) -> (u64, u64);
    /// 这一格是否接受该物品，例如燃料格只收燃料。
    fn accepts(&self, _slot: usize, _item: ItemId) -> bool {
        true
    }
    /// 窗口上是否显示“整理”按钮。箱子这类纯存放的容器返回 true。
    fn sortable(&self) -> bool {
        false
    }
    /// 窗口内容区逐行显示的只读文字（每行高 [`ROW_HEIGHT`]）；默认没有。
    fn rows(&self) -> &[String] {
        &[]
    }
    /// 标题栏右侧的一行状态文字，例如“运转中”或“停摆：电量不足”。默认没有。
    fn status(&self) -> Option<String> {
        None
    }
    /// 状态条色块的性质。
    fn tone(&self) -> Tone {
        Tone::Quiet
    }
    /// 机器区下方的一行读数（用时、产出、功率）；返回 `Some` 的机器一直返回，窗口据此留行。
    fn readout(&self) -> Option<String> {
        None
    }
    /// 这台机器的配方选项；没有可选配方的设备返回 `None`，窗口上就没有配方按钮。
    fn recipes(&self) -> Option<RecipePick> {
        None
    }
    /// 玩家点了配方按钮：`None` 为自动。设备落实选择，窗口不管结果。
    fn choose_recipe(&mut self, _choice: Option<u32>) {}
    /// 进汽阀设定（大型汽轮机）；没有的设备返回 `None`，窗口上就没有阀门按钮。
    fn valve(&self) -> Option<ValveSetting> {
        None
    }
    /// 玩家点了阀门按钮：新的进汽量（毫升/秒）。设备落实，窗口不管结果。
    fn set_valve(&mut self, _ml_s: u64) {}
}

pub struct MachineScreen {
    pub panel: SlotPanel,
    rect: Rect,
    origin: (f32, f32),
    size: (f32, f32),
    /// 配方列表开着时是页码。
    picker: Option<usize>,
    sounds: Vec<UiSound>,
}

impl MachineScreen {
    /// 窗口外框，查询栏据此避开它。
    pub(crate) fn panel_rect(&self) -> Rect {
        self.rect
    }

    /// `capacity` 是玩家背包的格数；背带加格后主背包不止三行。
    pub fn new(size: (f32, f32), machine: &dyn MachineModel, capacity: usize) -> Self {
        let spec = machine.spec();
        let step = SLOT_SIZE + SLOT_GAP;
        let main_rows = main_rows(capacity);
        let w = grid_width(9) + 2.0 * PAD;
        let top = if machine.status().is_some() {
            BAR_SPACE
        } else {
            0.0
        };
        let below = if machine.readout().is_some() {
            ROW_HEIGHT
        } else {
            0.0
        };
        let h = machine_height(spec.height + top + below, capacity);
        let rect = Rect::new(
            ((size.0 - w) / 2.0).floor(),
            ((size.1 - h) / 2.0).floor(),
            w,
            h,
        );
        let origin = (rect.x + PAD, rect.y + 28.0 + top);
        let mut slots: Vec<(Rect, Target)> = spec
            .slots
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let r = Rect::new(origin.0 + s.x, origin.1 + s.y, SLOT_SIZE, SLOT_SIZE);
                (
                    r,
                    Target {
                        region: Region::Machine,
                        index: i,
                    },
                )
            })
            .collect();
        let main_y = origin.1 + spec.height + below + 14.0;
        for (i, r) in grid_rects(origin.0, main_y, 9, main_rows)
            .into_iter()
            .enumerate()
        {
            if HOTBAR + i < capacity {
                slots.push((
                    r,
                    Target {
                        region: Region::Player,
                        index: HOTBAR + i,
                    },
                ));
            }
        }
        for (i, r) in grid_rects(origin.0, main_y + main_rows as f32 * step + 8.0, 9, 1)
            .into_iter()
            .enumerate()
        {
            slots.push((
                r,
                Target {
                    region: Region::Player,
                    index: i,
                },
            ));
        }
        Self {
            panel: SlotPanel::new(slots),
            rect,
            origin,
            size,
            picker: None,
            sounds: Vec::new(),
        }
    }

    /// 取出并清空本页待播放的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 标题栏右侧的“整理”按钮。
    fn sort_button(&self) -> Rect {
        Rect::new(
            self.rect.right() - PAD - 52.0,
            self.rect.y + 4.0,
            52.0,
            20.0,
        )
    }

    pub fn event(
        &mut self,
        ev: &UiEvent,
        data: &Data,
        player: &mut PlayerInv,
        machine: &mut dyn MachineModel,
    ) -> Vec<UiAction> {
        if self.picker.is_some() {
            if let Some(sound) = self.picker_event(ev, machine) {
                self.sounds.push(sound);
            }
            return Vec::new();
        }
        if matches!(ev, UiEvent::Key(Key::Inventory | Key::Escape)) {
            let rest = player
                .cursor
                .0
                .take()
                .and_then(|s| player.give(data.items, s));
            // 地面还不能保存附加数据，满包时维持界面和光标上的余量。
            if let Some(stack) = rest.filter(|s| s.data.is_some()) {
                player.cursor.0 = Some(stack);
                self.sounds.push(UiSound::Denied);
                return Vec::new();
            }
            let mut actions: Vec<_> = rest.into_iter().map(UiAction::Drop).collect();
            actions.push(UiAction::Closed);
            self.sounds.push(UiSound::Back);
            return actions;
        }
        if let UiEvent::Press {
            button: b @ (Button::Left | Button::Right),
            ..
        } = ev
        {
            if machine_recipe::click(
                machine,
                self.origin,
                self.panel.pointer,
                *b == Button::Right,
                &mut self.picker,
            ) {
                self.sounds.push(UiSound::Click);
                return Vec::new();
            }
        }
        if let UiEvent::Press {
            button: Button::Left,
            ..
        } = ev
        {
            let (x, y) = self.panel.pointer;
            if machine.sortable() {
                for which in [Deposit::All, Deposit::Matching] {
                    if self.deposit_button(which).contains(x, y) {
                        self.sounds.push(UiSound::Click);
                        return self.deposit(which, data, player, machine);
                    }
                }
            }
            if machine.sortable() && self.sort_button().contains(x, y) {
                let n = machine.inv().len();
                sort_range(data.items, machine.inv_mut(), 0..n, &[]);
                self.sounds.push(UiSound::Click);
                return Vec::new();
            }
        }
        let mut ctx = Ctx { player, machine };
        let events = self.panel.event(ev, data.items, &mut ctx);
        self.sounds.extend(self.panel.take_sounds());
        let mut actions = Vec::new();
        for e in events {
            match e {
                SlotEvent::Dropped(s) => actions.push(UiAction::Drop(s)),
                SlotEvent::Sort => {
                    ctx.player.sort_main(data.items);
                }
                SlotEvent::ToggleLock(i) => {
                    ctx.player.toggle_lock(i);
                    let locked = ctx.player.locked.contains(&i);
                    self.sounds.push(UiSound::Toggle(locked));
                }
                SlotEvent::Changed => {}
            }
        }
        actions
    }
}
