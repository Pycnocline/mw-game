//! 联机登录页绘制实现。

use super::connect::{ConnectPage, HINTS, LABELS, PASSWORD};
use crate::draw::{Align, DrawList, Rect};
use crate::theme::*;
use crate::widgets::{button, panel, text_field};

impl ConnectPage {
    pub(super) fn draw(&self, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        let p = self.panel_rect();
        panel(out, p, &crate::i18n::tr("ui.title.connect_title"));
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        for (i, value) in self.fields.iter().enumerate() {
            let r = self.field_rect(i);
            let active = self.focus == i;
            out.text(
                p.x + PAD,
                r.y - 17.0,
                crate::i18n::tr(LABELS[i]),
                TEXT_SIZE,
                TEXT_DIM,
                Align::Left,
            );
            let masked = if i == PASSWORD {
                "*".repeat(value.chars().count())
            } else {
                value.clone()
            };
            let placeholder = if i == PASSWORD && self.is_remembered() {
                crate::i18n::tr("ui.title.connect_remembered")
            } else {
                crate::i18n::tr(HINTS[i])
            };
            text_field(out, r, &masked, &placeholder, active, hover(r));
        }
        let [toggle, mode] = self.advanced_buttons();
        let text = crate::i18n::tr("ui.title.connect_advanced");
        button(out, toggle, &text, hover(toggle), true);
        if self.shows_mode() {
            let text = crate::i18n::tr(self.mode().label_key());
            button(out, mode, &text, hover(mode), true);
        }
        let buttons = self.buttons();
        if let Some(key) = self.error_key {
            let y = buttons[0].y - 20.0;
            let text = crate::i18n::tr(key);
            out.text(p.x + PAD, y, text, TEXT_SIZE, WARN, Align::Left);
        }
        let labels = [
            "ui.title.connect_btn",
            "ui.title.connect_register",
            "ui.manage.back",
        ];
        for (rect, key) in buttons.into_iter().zip(labels) {
            button(out, rect, &crate::i18n::tr(key), hover(rect), true);
        }
    }
}
