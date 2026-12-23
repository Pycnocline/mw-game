//! 标题页崩溃横幅与只读报告查看器的绘制逻辑。

use super::crash_banner::{banner_palette, CrashBannerView, LINE_H};
use crate::draw::{Align, DrawList, Rect};
use crate::theme::*;
use crate::widgets::{button, panel, scrollbar};

impl CrashBannerView {
    pub(super) fn draw_banner(&self, out: &mut DrawList) {
        let Some(banner) = self.banner.as_ref() else {
            return;
        };
        let r = self.banner_rect();
        let (view, dismiss) = self.banner_buttons();
        let (bg, edge, ink) = banner_palette(out.look);
        let look = std::mem::take(&mut out.look);
        out.fill(r, bg);
        out.frame(r, edge, 1.5);
        let msg = crate::i18n::tr_args("ui.title.crash_banner", &[("file", &banner.file_name)]);
        let shown = truncate_chars(&msg, ((view.x - r.x - PAD) / 7.5).max(12.0) as usize);
        out.plain_text(
            r.x + PAD,
            r.y + (r.h - TEXT_SIZE) / 2.0,
            shown,
            TEXT_SIZE,
            ink,
            Align::Left,
        );
        out.look = look;
        let hover = |rect: Rect| rect.contains(self.pointer.0, self.pointer.1);
        button(
            out,
            view,
            &crate::i18n::tr("ui.title.crash_view"),
            hover(view),
            true,
        );
        button(
            out,
            dismiss,
            &crate::i18n::tr("ui.title.crash_dismiss"),
            hover(dismiss),
            true,
        );
    }

    pub(super) fn draw_modal(&self, out: &mut DrawList) {
        let Some(banner) = self.banner.as_ref() else {
            return;
        };
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        let p = self.modal_rect();
        let title = crate::i18n::tr_args(
            "ui.title.crash_viewer_title",
            &[("file", &banner.file_name)],
        );
        panel(out, p, &title);
        let body = Rect::new(p.x + PAD, p.y + 42.0, p.w - 2.0 * PAD, p.h - 90.0);
        out.fill(body, SLOT);
        out.frame(body, PANEL_LIGHT, 1.0);
        let count = self.visible_lines();
        for (i, line) in self.lines.iter().skip(self.scroll).take(count).enumerate() {
            out.text(
                body.x + 8.0,
                body.y + 6.0 + i as f32 * LINE_H,
                line.clone(),
                TEXT_SIZE,
                TEXT,
                Align::Left,
            );
        }
        if self.lines.len() > count {
            let track = Rect::new(body.right() - 8.0, body.y + 2.0, 6.0, body.h - 4.0);
            scrollbar(out, track, self.scroll, self.lines.len(), count, false);
        }
        let (dismiss, close) = self.modal_buttons();
        let hover = |rect: Rect| rect.contains(self.pointer.0, self.pointer.1);
        button(
            out,
            dismiss,
            &crate::i18n::tr("ui.title.crash_dismiss"),
            hover(dismiss),
            true,
        );
        button(
            out,
            close,
            &crate::i18n::tr("ui.title.crash_close"),
            hover(close),
            true,
        );
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_owned();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}
