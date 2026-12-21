//! 按键页的绘制。

use super::board::{cap_rect, caps, State};
use super::layout::{Geometry, BUTTONS};
use super::KeysPage;
use crate::draw::{Align, DrawList, Rect};
use crate::keybinds::key_label;
use crate::settings::Settings;
use crate::theme::*;
use crate::widgets::{button, draw_focus_ring, panel, tooltip_lines};

fn text(out: &mut DrawList, r: Rect, label: impl Into<String>, color: crate::draw::Color) {
    out.text(
        r.x + r.w / 2.0,
        r.y + (r.h - TEXT_SIZE) / 2.0,
        label,
        TEXT_SIZE,
        color,
        Align::Center,
    );
}

fn chip(out: &mut DrawList, r: Rect, label: impl Into<String>, on: bool) {
    out.fill(r, if on { SLOT_HOVER } else { SLOT });
    out.frame(r, if on { ACCENT } else { PANEL_EDGE }, 1.0);
    text(out, r, label, TEXT);
}

impl KeysPage {
    /// 画整页。
    pub fn draw(&self, size: (f32, f32), pointer: (f32, f32), s: &Settings, out: &mut DrawList) {
        let g = Self::geometry(size);
        let hover = |r: Rect| r.contains(pointer.0, pointer.1);
        panel(out, g.panel, &crate::i18n::tr("key.page.title"));
        let shown = if self.search.is_empty() && !self.search_focus {
            crate::i18n::tr("key.page.search")
        } else {
            format!(
                "{}{}",
                self.search,
                if self.search_focus { "_" } else { "" }
            )
        };
        chip(out, g.search, shown, self.search_focus);
        chip(
            out,
            g.conflicts,
            crate::i18n::tr("key.page.only_conflicts"),
            self.only_conflicts,
        );
        for (i, tab) in self.tabs(s).into_iter().enumerate() {
            let r = Self::tab_rect(&g, i);
            chip(out, r, crate::i18n::tr(tab.label_key()), self.tab == tab);
        }
        self.draw_list(&g, pointer, s, out);
        let labels = ["reset", "export", "import", "back"];
        let first = self.rows(s).len();
        for (i, key) in labels.iter().enumerate().take(BUTTONS) {
            let label = crate::i18n::tr(&format!("key.page.{key}"));
            button(out, g.buttons[i], &label, hover(g.buttons[i]), true);
            if self.focus == Some(first + i) {
                draw_focus_ring(out, g.buttons[i]);
            }
        }
        let note = if self.note.is_empty() {
            crate::i18n::tr("key.page.help")
        } else {
            self.note.clone()
        };
        out.text(
            g.panel.x + g.panel.w / 2.0,
            g.panel.bottom() - 16.0,
            note,
            TEXT_SIZE,
            TEXT_DIM,
            Align::Center,
        );
        self.draw_board(&g, size, pointer, s, out);
    }

    fn draw_list(&self, g: &Geometry, pointer: (f32, f32), s: &Settings, out: &mut DrawList) {
        let map = s.keys.keymap();
        let rows = self.rows(s);
        if rows.is_empty() {
            text(out, g.list, crate::i18n::tr("key.page.empty"), TEXT_DIM);
        }
        let start = self.scroll.min(rows.len().saturating_sub(g.visible));
        for (line, (i, a)) in rows
            .iter()
            .enumerate()
            .skip(start)
            .take(g.visible)
            .enumerate()
        {
            let [row, key, reset, unbind] = Self::row_rects(g, line);
            let listening = self.listening.as_deref() == Some(a.id.as_str());
            if row.contains(pointer.0, pointer.1) || listening {
                out.fill(row, SLOT_HOVER);
            }
            let y = row.y + 3.0;
            let name = crate::i18n::tr(&a.name);
            out.text(row.x + 4.0, y, name, TEXT_SIZE, TEXT, Align::Left);
            let clash = map.conflicts(&a.id);
            let (info, color) = match clash.first() {
                Some(o) => {
                    let other = crate::i18n::tr(&o.name);
                    let msg = crate::i18n::tr_args("key.page.clash", &[("other", &other)]);
                    (msg, WARN)
                }
                None => {
                    let tab = self
                        .tabs(s)
                        .into_iter()
                        .find(|t| *t != super::Tab::All && t.holds(&a.scene));
                    let label = tab.map_or_else(String::new, |t| crate::i18n::tr(t.label_key()));
                    (label, TEXT_DIM)
                }
            };
            out.text(key.x - 8.0, y, info, TEXT_SIZE, color, Align::Right);
            let bound = if listening {
                crate::i18n::tr("key.page.listen")
            } else {
                key_label(map.binding(&a.id))
            };
            out.fill(key, SLOT);
            out.frame(key, if listening { ACCENT } else { PANEL_EDGE }, 1.0);
            let color = if clash.is_empty() { ACCENT } else { WARN };
            text(out, key, bound, color);
            let label = crate::i18n::tr("key.page.reset_one");
            chip(out, reset, label, reset.contains(pointer.0, pointer.1));
            chip(out, unbind, "×", unbind.contains(pointer.0, pointer.1));
            if self.focus == Some(i) {
                draw_focus_ring(out, row);
            }
        }
    }

    fn draw_board(
        &self,
        g: &Geometry,
        size: (f32, f32),
        pointer: (f32, f32),
        s: &Settings,
        out: &mut DrawList,
    ) {
        let Some((area, unit)) = g.board else {
            return;
        };
        let mut tip = None;
        for c in caps() {
            let r = cap_rect(area, unit, c);
            let (state, names) = self.key_state(s, c.3);
            let fill = match state {
                State::Free => SLOT,
                State::Used => ACCENT_DIM,
                State::Conflict => WARN,
                State::Fixed => PANEL_LIGHT,
            };
            out.fill(r, fill);
            let over = r.contains(pointer.0, pointer.1);
            let marked = over || self.key_filter == Some(c.3);
            out.frame(r, if marked { TEXT } else { PANEL_EDGE }, 1.0);
            let color = if state == State::Free { TEXT_DIM } else { TEXT };
            text(out, r, c.4, color);
            if over && !names.is_empty() {
                tip = Some(names);
            }
        }
        if let Some(names) = tip {
            let lines: Vec<&str> = names.iter().map(String::as_str).collect();
            tooltip_lines(out, &lines, pointer.0, pointer.1, size);
        }
    }
}
