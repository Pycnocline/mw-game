//! 同频箱与随身袋窗口的绘制。

use super::*;
use crate::widgets::{button, draw_focus_ring, panel, slot, tooltip};

impl FrequencyScreen {
    pub(crate) fn draw(&self, reg: &ItemRegistry, p: &PlayerInv, out: &mut DrawList) {
        out.fill(Rect::new(0., 0., self.size.0, self.size.1), SCRIM);
        let title = match self.view.charge {
            Some(n) => tr_args("ui.freq.pouch", &[("charge", &n.to_string())]),
            None => tr("ui.freq.chest"),
        };
        let frame = if self.opened() {
            self.panel
        } else {
            self.rect(0., 0., 372., 88.)
        };
        panel(out, frame, &format!("{title}   {:03}", self.edit));
        button(out, self.close(), "×", self.hover(self.close()), true);
        for (i, d) in STEPS.iter().enumerate() {
            let r = self.step(i);
            button(out, r, &format!("{d:+}"), self.hover(r), !self.waiting);
        }
        let apply = self.apply();
        let label = if self.verb() == Some("open") {
            tr("ui.freq.open")
        } else {
            tr("ui.label.apply")
        };
        let can_apply = self.verb().is_some() && !self.waiting;
        button(out, apply, &label, self.hover(apply), can_apply);
        if can_apply && self.edit != self.view.code {
            draw_focus_ring(out, apply);
        }
        let hint = if self.waiting {
            "ui.freq.wait"
        } else if self.edit != self.view.code {
            "ui.freq.choose"
        } else if self.opened() {
            "ui.freq.help"
        } else if self.view.charge == Some(0) {
            "ui.freq.empty"
        } else if self.view.paired {
            "ui.freq.cost"
        } else {
            "ui.freq.missing"
        };
        let (x, y) = (self.panel.x + 12., self.panel.y);
        out.text(x, y + 61., tr(hint), TEXT_SIZE, TEXT, Align::Left);
        if !self.opened() {
            return;
        }
        let mut bag = tr("ui.freq.bag");
        if p.inv.len() > 36 {
            bag.push_str(&format!(
                "   {}/{}",
                self.page + 1,
                p.inv.len().div_ceil(36)
            ));
        }
        out.text(x, y + 164., bag, TEXT_SIZE, TEXT_DIM, Align::Left);
        let mut tip = None;
        for i in 0..54 {
            let stack = self.stack(i, p);
            let r = self.cell(i);
            slot(out, reg, r, stack, self.hover(r), false);
            if self.hover(r) {
                tip = stack.map(|s| {
                    if s.data.is_some() {
                        tr("ui.freq.data")
                    } else {
                        item_def_name(reg.get(s.item))
                    }
                });
            }
        }
        if let Some(text) = tip {
            tooltip(out, &text, self.pointer.0, self.pointer.1, self.size);
        }
    }
}
