//! 设置页的绘制。

use super::*;
use crate::draw::{Align, DrawList, Rect};
use crate::theme::*;
use crate::widgets::{button, draw_focus_ring, panel, scrollbar, slider, tab};

impl SettingsPage {
    pub fn draw(&self, size: (f32, f32), pointer: (f32, f32), s: &Settings, out: &mut DrawList) {
        let g = self.geo(size, s);
        let entries = self.entries(s);
        let count = entries.len();
        panel(out, g.panel, &crate::i18n::tr("settings.title"));
        for (i, r) in g.tabs.iter().enumerate() {
            let tab_label = crate::i18n::tr(TABS[i].0);
            tab(
                out,
                *r,
                &tab_label,
                i == self.tab,
                r.contains(pointer.0, pointer.1),
            );
        }
        for (i, entry) in entries.iter().enumerate() {
            let Some(r) = self.cell_rect(&g, i) else {
                continue;
            };
            let hover = r.contains(pointer.0, pointer.1);
            match entry {
                Entry::Cell(Cell::Keys) => {
                    button(out, r, &crate::i18n::tr("settings.keys_btn"), hover, true)
                }
                Entry::Cell(Cell::PadBinds) => {
                    button(out, r, &crate::i18n::tr("settings.pad_btn"), hover, true)
                }
                Entry::Cell(Cell::PerfTest) => {
                    button(out, r, &crate::i18n::tr("settings.perf_btn"), hover, true)
                }
                Entry::Cell(Cell::Field(f)) => {
                    let locked = s.upscale.locked(*f);
                    if hover && !locked {
                        out.fill(r, SLOT_HOVER);
                    }
                    out.text(
                        r.x + 4.0,
                        r.y + 3.0,
                        label(*f),
                        TEXT_SIZE,
                        if locked { TEXT_DIM } else { TEXT },
                        Align::Left,
                    );
                    out.text(
                        r.right() - 4.0,
                        r.y + 3.0,
                        s.value_text(*f),
                        TEXT_SIZE,
                        if locked { TEXT_DIM } else { ACCENT },
                        Align::Right,
                    );
                    if !Settings::is_toggle(*f) {
                        slider(out, Self::slider(r), s.fraction(*f), hover, !locked);
                    }
                }
                Entry::Device(dev) => {
                    let selected = s.output_device.as_deref() == dev.as_deref();
                    if selected {
                        out.fill(r, PANEL_LIGHT);
                        out.fill(Rect::new(r.x, r.y, 3.0, r.h), ACCENT);
                    } else if hover {
                        out.fill(r, SLOT_HOVER);
                    }
                    let name = dev
                        .clone()
                        .unwrap_or_else(|| crate::i18n::tr("settings.audio.device_default"));
                    let prefix = crate::i18n::tr("settings.audio.device_label");
                    out.text(
                        r.x + 6.0,
                        r.y + 3.0,
                        format!("{prefix}: {name}"),
                        TEXT_SIZE,
                        if selected { TEXT } else { TEXT_DIM },
                        Align::Left,
                    );
                    if selected {
                        out.text(
                            r.right() - 4.0,
                            r.y + 3.0,
                            crate::i18n::tr("settings.audio.device_selected"),
                            TEXT_SIZE,
                            ACCENT,
                            Align::Right,
                        );
                    }
                }
            }
            if self.focus.is_some_and(|f| f.index == i) {
                draw_focus_ring(out, r);
            }
        }
        if let Some(t) = self.track(&g, count) {
            scrollbar(
                out,
                t,
                self.scroll,
                self.total_rows(&g, count),
                g.visible_rows,
                self.bar_drag,
            );
        }
        if let (Some(nr), Some(msg)) = (g.notice_rect, self.notice(s)) {
            out.text(
                nr.x + nr.w / 2.0,
                nr.y + 2.0,
                &msg,
                TEXT_SIZE,
                WARN,
                Align::Center,
            );
        }
        button(
            out,
            g.done,
            &crate::i18n::tr("settings.done"),
            g.done.contains(pointer.0, pointer.1),
            true,
        );
    }
}
