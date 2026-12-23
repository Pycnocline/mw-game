//! 设置表单页的绘制。

use super::{FormField, FormScreen, STEPS};
use crate::draw::{Align, DrawList, Rect};
use crate::theme::*;
use crate::widgets::{button, draw_focus_ring, panel, slot};
use mw_items::{ItemId, ItemRegistry, ItemStack};

impl FormScreen {
    pub fn draw(&self, reg: &ItemRegistry, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        panel(out, self.rect, &self.title);
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let stack = |id: ItemId| Some(ItemStack::new(id, 1));
        let text = |out: &mut DrawList, x: f32, y: f32, s: &str, align| {
            out.text(x, y, s, TEXT_SIZE, TEXT, align);
        };
        for (row, field) in self.fields.iter().enumerate() {
            let at = self.label_rect(row);
            let label = match field {
                FormField::Choice { label, .. }
                | FormField::Number { label, .. }
                | FormField::Items { label, .. } => label,
            };
            text(out, at.x, at.y + 11.0, label, Align::Left);
            match field {
                FormField::Choice { options, at, .. } => {
                    let r = self.choice_rect(row);
                    let shown = options.get(*at).map_or("", String::as_str);
                    button(out, r, shown, hover(r), true);
                }
                FormField::Number { value, .. } => {
                    let rects = self.step_rects(row);
                    for (r, (_, name)) in rects.into_iter().zip(STEPS) {
                        button(out, r, name, hover(r), true);
                    }
                    let box_x = rects[1].right() + 2.0;
                    let box_w = (rects[2].x - box_x - 2.0).max(0.0);
                    let readout = Rect::new(box_x, rects[1].y, box_w, rects[1].h);
                    out.fill(readout, SLOT);
                    out.frame(readout, PANEL_EDGE, 1.0);
                    let x = readout.x + readout.w / 2.0;
                    let s = value.to_string();
                    text(out, x, rects[1].y + 11.0, &s, Align::Center);
                }
                FormField::Items { items, .. } => {
                    if row == self.selected {
                        draw_focus_ring(out, at);
                    }
                    for (r, &id) in self.chips(row, items.len()).into_iter().zip(items) {
                        slot(out, reg, r, stack(id), hover(r), false);
                    }
                }
            }
        }
        if self.has_items() {
            out.text(
                self.rect.x + PAD,
                self.row_y(self.fields.len()) + 4.0,
                crate::i18n::tr("ui.list.candidates"),
                TEXT_SIZE,
                TEXT_DIM,
                Align::Left,
            );
        }
        let taken: &[ItemId] = match self.fields.get(self.selected) {
            Some(FormField::Items { items, .. }) => items,
            _ => &[],
        };
        for (r, &id) in self.candidate_cells().into_iter().zip(&self.candidates) {
            slot(out, reg, r, stack(id), hover(r), taken.contains(&id));
        }
        let (apply, remove, cancel) = self.buttons();
        let tr = crate::i18n::tr;
        button(out, apply, &tr("ui.label.apply"), hover(apply), true);
        if let Some(r) = remove {
            button(out, r, &tr("ui.form.remove"), hover(r), true);
        }
        button(out, cancel, &tr("ui.label.cancel"), hover(cancel), true);
    }
}
