//! 终端下半部的玩家背包与快捷栏。
//!
//! 格子交互沿用 [`SlotPanel`]，拿起、放下、拖动分配和别的窗口一样，记下的操作由宿主翻成
//! 动作。存进库网的部分只交出意图：[`UiAction::VaultPut`] 与 [`UiAction::VaultPutCursor`]，
//! 实际扣多少由游戏按网络装得下的量决定。

use mw_items::player::HOTBAR;
use mw_items::{Cursor, Inventory, ItemId, ItemRegistry, ItemStack, PlayerInv};

use super::*;
use crate::draw::DrawList;
use crate::slot_ops::{record, SlotOp, KIND_GRID_CLEAR};
use crate::slot_view::{draw_locks, draw_pointer, draw_slots};
use crate::slots::{Containers, Region, SlotEvent, SlotPanel, Target};

const GAP: f32 = 4.0;

/// 背包区占的高度（含与合成区之间的空隙）。
pub(super) fn height(capacity: usize) -> f32 {
    let main = capacity.saturating_sub(HOTBAR).div_ceil(COLS);
    6.0 + (main + 1) as f32 * PITCH + GAP
}

pub(super) struct Bag {
    panel: SlotPanel,
    /// 这次按下时刚从背包格拿起了物品：拖到网格上松开就存进去。
    lifted: bool,
    /// 最近一次 Shift 点存进去的物品，Shift 双击时把同种的一起存。
    sent: Option<ItemId>,
}

impl Bag {
    /// 贴着窗口底边排：主背包在上，快捷栏在下。
    pub(super) fn new(window: Rect, capacity: usize) -> Self {
        let main = capacity.saturating_sub(HOTBAR);
        let top = window.bottom() - PAD - height(capacity) + 6.0;
        let at = |col: usize, y: f32| Rect::new(window.x + PAD + col as f32 * PITCH, y, CELL, CELL);
        let mut slots = Vec::new();
        for i in 0..main {
            let index = HOTBAR + i;
            let rect = at(i % COLS, top + (i / COLS) as f32 * PITCH);
            slots.push((
                rect,
                Target {
                    region: Region::Player,
                    index,
                },
            ));
        }
        let hotbar_y = top + main.div_ceil(COLS) as f32 * PITCH + GAP;
        for index in 0..HOTBAR.min(capacity) {
            slots.push((
                at(index, hotbar_y),
                Target {
                    region: Region::Player,
                    index,
                },
            ));
        }
        Self {
            panel: SlotPanel::new(slots),
            lifted: false,
            sent: None,
        }
    }
}

struct Main<'a>(&'a mut PlayerInv);

impl Containers for Main<'_> {
    fn parts(&mut self, region: Region) -> Option<(&mut Inventory, &mut Cursor)> {
        (region == Region::Player).then_some((&mut self.0.inv, &mut self.0.cursor))
    }

    fn cursor(&mut self) -> &mut Cursor {
        &mut self.0.cursor
    }

    // Shift 点在这里是存进库网，由 `bag_event` 先截走。
    fn quick_move(&mut self, _reg: &ItemRegistry, _t: Target) {}

    fn take_result(&mut self, _reg: &ItemRegistry, _all: bool) {}
}

impl VaultScreen {
    /// 背包格的屏幕矩形，`index` 是主背包格号（0 起是快捷栏）。
    pub fn bag_rect(&self, index: usize) -> Option<Rect> {
        let slots = &self.bag.panel.slots;
        slots
            .iter()
            .find(|(_, t)| t.index == index)
            .map(|&(r, _)| r)
    }

    pub(crate) fn take_ops(&mut self) -> Vec<SlotOp> {
        std::mem::take(&mut self.bag.panel.ops)
    }

    /// 关窗：光标上拿着的东西退回背包，放不下的丢出。
    pub(super) fn close(&mut self, reg: &ItemRegistry, player: &mut PlayerInv) -> Vec<UiAction> {
        let mut actions = Vec::new();
        if let Some(held) = player.cursor.0.take() {
            let at = Target {
                region: Region::Player,
                index: 0,
            };
            record(&mut self.bag.panel.ops, at, KIND_GRID_CLEAR, 0, 0);
            actions.extend(player.give(reg, held).map(UiAction::Drop));
        }
        actions.push(UiAction::Closed);
        self.push_sound(UiSound::Back);
        actions
    }

    fn forward(
        &mut self,
        ev: &UiEvent,
        reg: &ItemRegistry,
        player: &mut PlayerInv,
    ) -> Vec<UiAction> {
        let events = self.bag.panel.event(ev, reg, &mut Main(player));
        let panel_sounds = self.bag.panel.take_sounds();
        let mut actions = Vec::new();
        for e in events {
            match e {
                SlotEvent::Dropped(s) => actions.push(UiAction::Drop(s)),
                SlotEvent::ToggleLock(i) => {
                    player.toggle_lock(i);
                    self.push_sound(UiSound::Toggle(player.locked.contains(&i)));
                }
                _ => {}
            }
        }
        self.sounds.extend(panel_sounds);
        actions
    }

    /// 背包区和光标相关的事件；返回 `None` 表示交给窗口其余部分处理。
    pub(super) fn bag_event(
        &mut self,
        ev: &UiEvent,
        reg: &ItemRegistry,
        player: &mut PlayerInv,
    ) -> Option<Vec<UiAction>> {
        let (x, y) = self.pointer;
        let over_slot = self.bag.panel.hit();
        let held = player.cursor.0;
        match *ev {
            UiEvent::Move { .. } => Some(self.forward(ev, reg, player)),
            UiEvent::Press { button, shift } => {
                self.bag.lifted = false;
                if let Some(t) = over_slot {
                    if shift && button == Button::Left {
                        let stack = player.inv.get(t.index);
                        self.bag.sent = stack.map(|s| s.item).or(self.bag.sent);
                        return Some(match stack {
                            Some(_) => vec![UiAction::VaultPut { slot: t.index }],
                            None => vec![],
                        });
                    }
                    let actions = self.forward(ev, reg, player);
                    self.bag.lifted = held.is_none() && player.cursor.0.is_some();
                    return Some(actions);
                }
                let c = held?;
                if self.grid_rect().contains(x, y) {
                    return Some(match button {
                        Button::Middle => vec![],
                        b => vec![UiAction::VaultPutCursor {
                            one: b == Button::Right,
                        }],
                    });
                }
                if button != Button::Middle {
                    if let Some(actions) = self.place_held(c.item.0) {
                        return Some(if button == Button::Left {
                            actions
                        } else {
                            vec![]
                        });
                    }
                }
                // 窗口外点击和别的窗口一样是丢出；窗口里的按钮照常可点。
                let outside = !self.rect.contains(x, y)
                    && !(0..=JOBS_BUTTON).any(|i| self.side_rect(i).contains(x, y));
                outside.then(|| self.forward(ev, reg, player))
            }
            UiEvent::Release { button } => {
                let lifted = std::mem::take(&mut self.bag.lifted);
                if lifted && button == Button::Left && self.grid_rect().contains(x, y) {
                    return Some(vec![UiAction::VaultPutCursor { one: false }]);
                }
                Some(self.forward(ev, reg, player))
            }
            UiEvent::DoubleClick { shift: true } => {
                over_slot?;
                let item = self.bag.sent?;
                let same = |i: &usize| {
                    let s: Option<ItemStack> = player.inv.get(*i);
                    s.is_some_and(|s| s.item == item && s.data.is_none())
                };
                Some(
                    (0..player.inv.len())
                        .filter(same)
                        .map(|slot| UiAction::VaultPut { slot })
                        .collect(),
                )
            }
            UiEvent::DoubleClick { shift: false } => {
                over_slot?;
                Some(self.forward(ev, reg, player))
            }
            UiEvent::Key(Key::Number(_)) => {
                over_slot?;
                Some(self.forward(ev, reg, player))
            }
            // 指着背包格按数字键是换快捷栏，不进搜索框。
            UiEvent::Char(c) if c.is_ascii_digit() && over_slot.is_some() => Some(vec![]),
            _ => None,
        }
    }

    pub(super) fn draw_bag(&self, reg: &ItemRegistry, player: &PlayerInv, out: &mut DrawList) {
        let stack = |t: Target| player.inv.get(t.index);
        let held = |t: Target| t.index == player.selected;
        draw_slots(out, reg, &self.bag.panel, &stack, &held);
        draw_locks(out, &self.bag.panel, &player.locked);
    }

    /// 光标上的物品和背包格的悬停提示，最后画。
    pub(super) fn draw_held(&self, reg: &ItemRegistry, player: &PlayerInv, out: &mut DrawList) {
        let stack = |t: Target| player.inv.get(t.index);
        draw_pointer(out, reg, &self.bag.panel, player.cursor, &stack, self.size);
        let (x, y) = self.pointer;
        if player.cursor.0.is_some() && self.grid_rect().contains(x, y) {
            out.frame(self.grid_rect(), CYAN, 2.0);
        }
    }
}
