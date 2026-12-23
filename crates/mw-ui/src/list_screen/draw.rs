//! 物品名单页的绘制。

use super::*;
use crate::widgets::{button, draw_focus_ring, panel, slot};

impl ListScreen {
    pub fn draw(&self, reg: &ItemRegistry, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        if let Some(editor) = &self.editor {
            return self.draw_editor(editor, reg, out);
        }
        panel(out, self.rect, &self.title);
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let stack = |id: ItemId| Some(ItemStack::new(id, 1));
        for (n, row) in self.rows.iter().enumerate() {
            let label = self.row_label(n);
            let on = n == self.selected;
            out.fill(label, if hover(label) { SLOT_HOVER } else { SLOT });
            out.frame(label, PANEL_EDGE, 1.0);
            if on {
                draw_focus_ring(out, label);
            }
            out.text(
                label.x + 6.0,
                label.y + 11.0,
                &row.label,
                TEXT_SIZE,
                TEXT,
                Align::Left,
            );
            let rb = self.rule_button(n);
            button(out, rb, &crate::i18n::tr("ui.rule.button"), hover(rb), true);
            if let Some(text) = &row.rule {
                let r = self.summary(n);
                button(out, r, &rules::summary(text, reg), hover(r), true);
                continue;
            }
            for (r, &id) in self.chips(n).into_iter().zip(&row.items) {
                slot(out, reg, r, stack(id), hover(r), false);
            }
        }
        out.text(
            self.rect.x + PAD,
            self.row_y(self.rows.len()) + 4.0,
            crate::i18n::tr("ui.list.candidates"),
            TEXT_SIZE,
            TEXT_DIM,
            Align::Left,
        );
        for (r, &id) in self.candidate_cells().into_iter().zip(&self.candidates) {
            let taken = self.rows[self.selected].items.contains(&id);
            slot(out, reg, r, stack(id), hover(r), taken);
        }
        let (apply, cancel) = self.buttons();
        button(
            out,
            apply,
            &crate::i18n::tr("ui.label.apply"),
            hover(apply),
            true,
        );
        button(
            out,
            cancel,
            &crate::i18n::tr("ui.label.cancel"),
            hover(cancel),
            true,
        );
    }
}
