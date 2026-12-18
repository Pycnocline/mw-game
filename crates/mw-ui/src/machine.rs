//! 机器界面框架：设备实现 `MachineModel` 描述槽位和量表，界面负责布局与交互。

use mw_items::player::{HOTBAR, PLAYER_SLOTS};
use mw_items::transfer::quick_move_within;
use mw_items::{Cursor, Inventory, ItemId, ItemRegistry, PlayerInv};

use crate::action::UiAction;
use crate::draw::{Align, Color, DrawList, Rect};
use crate::input::{Key, UiEvent};
use crate::slot_view::{draw_pointer, draw_slots};
use crate::slots::{Containers, Region, SlotEvent, SlotPanel, Target};
use crate::theme::*;
use crate::widgets::{bar, grid_rects, grid_width, panel, tooltip, vbar};
use crate::Data;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotRole {
    Input,
    Fuel,
    /// 只能取出，不能放入。
    Output,
}

/// 槽位位置相对机器区左上角，单位为逻辑像素。
#[derive(Clone, Debug)]
pub struct SlotSpec {
    pub x: f32,
    pub y: f32,
    pub role: SlotRole,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GaugeKind {
    /// 加工进度，横向。
    Progress,
    /// 能量，竖向。
    Energy,
    /// 流体，竖向，带液体颜色。
    Fluid(Color),
}

#[derive(Clone, Debug)]
pub struct GaugeSpec {
    pub rect: Rect,
    pub kind: GaugeKind,
    pub label: String,
}

#[derive(Clone, Debug)]
pub struct MachineSpec {
    pub title: String,
    /// 机器区高度，背包区紧接其下。
    pub height: f32,
    pub slots: Vec<SlotSpec>,
    pub gauges: Vec<GaugeSpec>,
}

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
}

pub struct MachineScreen {
    pub panel: SlotPanel,
    rect: Rect,
    origin: (f32, f32),
    size: (f32, f32),
}

struct Ctx<'a> {
    player: &'a mut PlayerInv,
    machine: &'a mut dyn MachineModel,
}

impl Containers for Ctx<'_> {
    fn parts(&mut self, region: Region) -> Option<(&mut Inventory, &mut Cursor)> {
        match region {
            Region::Player => Some((&mut self.player.inv, &mut self.player.cursor)),
            Region::Machine => Some((self.machine.inv_mut(), &mut self.player.cursor)),
            _ => None,
        }
    }

    fn cursor(&mut self) -> &mut Cursor {
        &mut self.player.cursor
    }

    fn allows(&self, t: Target, item: ItemId) -> bool {
        match t.region {
            Region::Player => true,
            Region::Machine => {
                self.machine
                    .spec()
                    .slots
                    .get(t.index)
                    .is_some_and(|s| s.role != SlotRole::Output)
                    && self.machine.accepts(t.index, item)
            }
            _ => false,
        }
    }

    fn quick_move(&mut self, reg: &ItemRegistry, t: Target) {
        match t.region {
            Region::Machine => {
                if let Some(s) = self.machine.inv().get(t.index) {
                    let rest = self.player.inv.insert(reg, s);
                    self.machine.inv_mut().set(t.index, rest);
                }
            }
            Region::Player => {
                let Some(mut s) = self.player.inv.get(t.index) else {
                    return;
                };
                for i in 0..self.machine.spec().slots.len() {
                    let ok = self.allows(
                        Target {
                            region: Region::Machine,
                            index: i,
                        },
                        s.item,
                    );
                    if ok {
                        match self.machine.inv_mut().insert_into(reg, s, i..i + 1) {
                            Some(rest) => s = rest,
                            None => {
                                self.player.inv.set(t.index, None);
                                return;
                            }
                        }
                    }
                }
                self.player.inv.set(t.index, Some(s));
                let to = if t.index < HOTBAR {
                    HOTBAR..PLAYER_SLOTS
                } else {
                    0..HOTBAR
                };
                quick_move_within(reg, &mut self.player.inv, t.index, to);
            }
            _ => {}
        }
    }

    fn take_result(&mut self, _reg: &ItemRegistry, _all: bool) {}
}

impl MachineScreen {
    pub fn new(size: (f32, f32), machine: &dyn MachineModel) -> Self {
        let spec = machine.spec();
        let step = SLOT_SIZE + SLOT_GAP;
        let w = grid_width(9) + 2.0 * PAD;
        let h = 28.0 + spec.height + 14.0 + 3.0 * step + 8.0 + SLOT_SIZE + PAD + 4.0;
        let rect = Rect::new(
            ((size.0 - w) / 2.0).floor(),
            ((size.1 - h) / 2.0).floor(),
            w,
            h,
        );
        let origin = (rect.x + PAD, rect.y + 28.0);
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
        let main_y = origin.1 + spec.height + 14.0;
        for (i, r) in grid_rects(origin.0, main_y, 9, 3).into_iter().enumerate() {
            slots.push((
                r,
                Target {
                    region: Region::Player,
                    index: HOTBAR + i,
                },
            ));
        }
        for (i, r) in grid_rects(origin.0, main_y + 3.0 * step + 8.0, 9, 1)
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
        }
    }

    pub fn event(
        &mut self,
        ev: &UiEvent,
        data: &Data,
        player: &mut PlayerInv,
        machine: &mut dyn MachineModel,
    ) -> Vec<UiAction> {
        if matches!(ev, UiEvent::Key(Key::Inventory | Key::Escape)) {
            let rest = player
                .cursor
                .0
                .take()
                .and_then(|s| player.give(data.items, s));
            let mut actions: Vec<_> = rest.into_iter().map(UiAction::Drop).collect();
            actions.push(UiAction::Closed);
            return actions;
        }
        let mut ctx = Ctx { player, machine };
        let events = self.panel.event(ev, data.items, &mut ctx);
        let mut actions = Vec::new();
        for e in events {
            match e {
                SlotEvent::Dropped(s) => actions.push(UiAction::Drop(s)),
                SlotEvent::Sort => ctx.player.sort_main(data.items),
                SlotEvent::Changed => {}
            }
        }
        actions
    }

    pub fn draw(
        &self,
        data: &Data,
        player: &PlayerInv,
        machine: &dyn MachineModel,
        out: &mut DrawList,
    ) {
        let reg = data.items;
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        panel(out, self.rect, &machine.spec().title);
        let stack_at = |t: Target| match t.region {
            Region::Player => player.inv.get(t.index),
            Region::Machine => machine.inv().get(t.index),
            _ => None,
        };
        draw_slots(out, reg, &self.panel, &stack_at, &|t| {
            t.region == Region::Player && t.index == player.selected
        });
        let (px, py) = self.panel.pointer;
        let mut hint = None;
        for (i, g) in machine.spec().gauges.iter().enumerate() {
            let r = Rect::new(
                self.origin.0 + g.rect.x,
                self.origin.1 + g.rect.y,
                g.rect.w,
                g.rect.h,
            );
            let (v, max) = machine.gauge(i);
            let f = if max == 0 { 0.0 } else { v as f32 / max as f32 };
            match g.kind {
                GaugeKind::Progress => bar(out, r, f, ACCENT),
                GaugeKind::Energy => vbar(out, r, f, ENERGY),
                GaugeKind::Fluid(c) => vbar(out, r, f, c),
            }
            if r.contains(px, py) {
                hint = Some(format!("{} {v}/{max}", g.label));
            }
            if matches!(g.kind, GaugeKind::Progress) {
                out.text(
                    r.x + r.w / 2.0,
                    r.bottom() + 2.0,
                    format!("{}%", (f * 100.0) as u32),
                    TEXT_SIZE,
                    TEXT_DIM,
                    Align::Center,
                );
            }
        }
        draw_pointer(out, reg, &self.panel, player.cursor, &stack_at, self.size);
        if let Some(h) = hint {
            tooltip(out, &h, px, py, self.size);
        }
    }
}
