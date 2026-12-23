//! 按键页的绘制。

use super::board::{cap_rect, caps, State};
use super::layout::{Geometry, BUTTONS};
use super::KeysPage;
use crate::draw::{Align, Color, DrawList, Rect};
use crate::keybinds::key_label;
use crate::settings::Settings;
use crate::skin::Look;
use crate::theme::*;
use crate::widgets::{button, draw_focus_ring, panel, tab as draw_tab, text_field, tooltip_lines};

fn text(out: &mut DrawList, r: Rect, label: impl Into<String>, color: Color) {
    out.text(
        r.x + r.w / 2.0,
        r.y + (r.h - TEXT_SIZE) / 2.0,
        label,
        TEXT_SIZE,
        color,
        Align::Center,
    );
}

fn chip(out: &mut DrawList, r: Rect, label: impl Into<String>, on: bool, hover: bool) {
    let bg = if on {
        PANEL_LIGHT
    } else if hover {
        SLOT_HOVER
    } else {
        SLOT
    };
    let border = if on || hover { ACCENT } else { PANEL_EDGE };
    out.fill(r, bg);
    out.frame(r, border, if on { 1.5 } else { 1.0 });
    text(out, r, label, if on { TEXT } else { TEXT_DIM });
}

impl KeysPage {
    /// 画整页。
    pub fn draw(&self, size: (f32, f32), pointer: (f32, f32), s: &Settings, out: &mut DrawList) {
        let g = Self::geometry(size);
        let hover = |r: Rect| r.contains(pointer.0, pointer.1);
        panel(out, g.panel, &crate::i18n::tr("key.page.title"));
        text_field(
            out,
            g.search,
            &self.search,
            &crate::i18n::tr("key.page.search"),
            self.search_focus,
            hover(g.search),
        );
        chip(
            out,
            g.conflicts,
            crate::i18n::tr("key.page.only_conflicts"),
            self.only_conflicts,
            hover(g.conflicts),
        );
        for (i, tab) in self.tabs(s).into_iter().enumerate() {
            let r = Self::tab_rect(&g, i);
            draw_tab(
                out,
                r,
                &crate::i18n::tr(tab.label_key()),
                self.tab == tab,
                hover(r),
            );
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
            chip(
                out,
                reset,
                label,
                false,
                reset.contains(pointer.0, pointer.1),
            );
            chip(
                out,
                unbind,
                "×",
                false,
                unbind.contains(pointer.0, pointer.1),
            );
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
            let color = match (state, out.look) {
                (State::Free, _) => TEXT_DIM,
                (State::Used | State::Conflict, Look::Light) => {
                    let look = std::mem::take(&mut out.look);
                    text(out, r, c.4, Color::rgb(0xffffff));
                    out.look = look;
                    if over && !names.is_empty() {
                        tip = Some(names);
                    }
                    continue;
                }
                _ => TEXT,
            };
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
