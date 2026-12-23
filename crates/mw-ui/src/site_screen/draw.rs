//! 站点页的绘制：状态行、共享滚动条、分层图与带焦点环的按钮。

use super::*;
use crate::widgets::{button, draw_focus_ring, panel, scrollbar};

impl SiteScreen {
    pub fn draw(&self, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        panel(out, self.rect, &self.title);
        let has_scroll = self.shown < self.rows.len();
        let text_right = if has_scroll {
            self.scrollbar_track().x - 4.0
        } else {
            self.rect.right() - PAD
        };
        let visible = self.rows.iter().enumerate().skip(self.first);
        for (line, (i, row)) in visible.take(self.shown).enumerate() {
            let y = self.rect.y + 28.0 + line as f32 * ROW_H;
            let mut x = self.rect.x + PAD;
            let tone = self.tones.get(i).copied().unwrap_or_default();
            if let Some(color) = crate::machine_status::color(tone) {
                out.fill(Rect::new(x, y + 1.0, 5.0, TEXT_SIZE), color);
                x += 10.0;
            }
            out.text(x, y, row, TEXT_SIZE, TEXT, Align::Left);
        }
        if has_scroll {
            let track = self.scrollbar_track();
            let active = self.dragging_scroll || track.contains(self.pointer.0, self.pointer.1);
            scrollbar(out, track, self.first, self.rows.len(), self.shown, active);
            let text = format!(
                "{}–{} / {}",
                self.first + 1,
                self.first + self.shown,
                self.rows.len()
            );
            let y = self.rows_bottom() - ROW_H;
            out.text(text_right, y, &text, TEXT_SIZE, TEXT_DIM, Align::Right);
        }
        let origin = (self.rect.x + PAD, self.rows_bottom() + PAD);
        site_diagram::draw(
            out,
            &self.layers,
            origin,
            self.rect.w - 2.0 * PAD,
            self.cell,
        );
        let close = crate::i18n::tr("ui.label.close");
        let labels = self.buttons.iter().chain(std::iter::once(&close));
        for (i, label) in labels.enumerate() {
            let r = self.button_rect(i);
            button(
                out,
                r,
                label,
                r.contains(self.pointer.0, self.pointer.1),
                true,
            );
            if self.focus == Some(i) {
                draw_focus_ring(out, r);
            }
        }
    }
}
