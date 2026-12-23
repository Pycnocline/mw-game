//! 机器窗口的绘制，以及盖在它上面的配方列表的操作。

use super::deposit::Deposit;
use mw_items::PlayerInv;

use super::{GaugeKind, MachineModel, MachineScreen, ROW_HEIGHT};
use crate::draw::{Align, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::machine_recipe;
use crate::machine_status::{self, BAR_SPACE};
use crate::slot_view::{draw_locks, draw_pointer, draw_slots};
use crate::slots::{Region, Target};
use crate::theme::*;
use crate::ui_audio::UiSound;
use crate::widgets::{bar, button, draw_focus_ring, panel, tooltip, vbar};
use crate::Data;

impl MachineScreen {
    /// 配方列表开着时只认选行、翻页和关闭。
    pub(super) fn picker_event(
        &mut self,
        ev: &UiEvent,
        machine: &mut dyn MachineModel,
    ) -> Option<UiSound> {
        let (Some(page), Some(pick)) = (self.picker, machine.recipes()) else {
            self.picker = None;
            return None;
        };
        match *ev {
            UiEvent::Move { x, y } => self.panel.pointer = (x, y),
            UiEvent::Scroll(d) => {
                self.picker = Some(machine_recipe::scroll(&pick, self.rect, page, d));
            }
            UiEvent::Key(Key::Inventory | Key::Escape) => {
                self.picker = None;
                return Some(UiSound::Back);
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => {
                let at = self.panel.pointer;
                if let Some(choice) = machine_recipe::row_at(&pick, self.rect, page, at) {
                    machine.choose_recipe(choice);
                    self.picker = None;
                    return Some(UiSound::Click);
                }
            }
            UiEvent::Press {
                button: Button::Right,
                ..
            } => {
                self.picker = None;
                return Some(UiSound::Back);
            }
            _ => {}
        }
        None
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
        for (i, row) in machine.rows().iter().enumerate() {
            out.text(
                self.origin.0,
                self.origin.1 + i as f32 * ROW_HEIGHT,
                row.clone(),
                TEXT_SIZE,
                TEXT_DIM,
                Align::Left,
            );
        }
        let stack_at = |t: Target| match t.region {
            Region::Player => player.inv.get(t.index),
            Region::Machine => machine.inv().get(t.index),
            _ => None,
        };
        draw_slots(out, reg, &self.panel, &stack_at, &|t| {
            t.region == Region::Player && t.index == player.selected
        });
        draw_locks(out, &self.panel, &player.locked);
        for &(rect, t) in &self.panel.slots {
            if t.region == Region::Player && player.locked.contains(&t.index) {
                out.frame(rect.inset(1.0), ENERGY, 1.0);
            }
        }
        if let Some(target) = self.panel.hit() {
            if let Some(&(rect, _)) = self.panel.slots.iter().find(|&&(_, t)| t == target) {
                draw_focus_ring(out, rect);
            }
        }
        let (px, py) = self.panel.pointer;
        if let Some(text) = machine.readout() {
            let y = self.origin.1 + machine.spec().height;
            out.text(self.origin.0, y, text, TEXT_SIZE, TEXT_DIM, Align::Left);
        }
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
                    r.bottom() + 4.0,
                    format!("{}%", (f * 100.0) as u32),
                    TEXT_SIZE,
                    TEXT_DIM,
                    Align::Center,
                );
            }
        }
        if machine.sortable() {
            let r = self.sort_button();
            button(
                out,
                r,
                &crate::i18n::tr("ui.machine.sort"),
                r.contains(px, py),
                true,
            );
            for (which, key) in [
                (Deposit::All, "ui.machine.deposit_all"),
                (Deposit::Matching, "ui.machine.deposit_same"),
            ] {
                let r = self.deposit_button(which);
                button(out, r, &crate::i18n::tr(key), r.contains(px, py), true);
            }
        }
        if let Some(text) = machine.status() {
            let bar = Rect::new(
                self.origin.0,
                self.rect.y + 28.0,
                self.rect.w - 2.0 * PAD,
                BAR_SPACE - 6.0,
            );
            machine_status::draw(out, bar, machine.tone(), &text, (px, py), self.size);
        }
        if let (Some(page), Some(pick)) = (self.picker, machine.recipes()) {
            machine_recipe::draw_picker(out, reg, self.rect, &pick, page, (px, py));
            return;
        }
        machine_recipe::draw_controls(out, self.origin, machine, (px, py), self.size);
        draw_pointer(out, reg, &self.panel, player.cursor, &stack_at, self.size);
        if let Some(h) = hint {
            tooltip(out, &h, px, py, self.size);
        }
    }
}
