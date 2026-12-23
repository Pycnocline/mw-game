//! 世界管理面板的绘制实现。

use super::manage::{Prompt, WorldManager, VISIBLE_ROWS};
use crate::draw::{Align, DrawList, Rect};
use crate::theme::*;
use crate::widgets::{button, draw_focus_ring, panel, scrollbar, text_field};

impl WorldManager {
    pub(super) fn draw(&self, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        let p = self.panel_rect();
        panel(out, p, &crate::i18n::tr("ui.title.manage"));
        if self.worlds.is_empty() {
            out.text(
                p.x + p.w / 2.0,
                p.y + 96.0,
                crate::i18n::tr("ui.manage.empty"),
                TITLE_SIZE,
                TEXT_DIM,
                Align::Center,
            );
        } else {
            self.draw_rows(out);
            self.draw_info(out, p);
        }
        let has_world = self.current().is_some();
        let has_backup = self.current_backup().is_some();
        let labels = ["open", "rename", "copy", "backup", "restore", "delete"]
            .map(|k| crate::i18n::tr(&format!("ui.manage.action.{k}")));
        let enabled = [
            has_world, has_world, has_world, has_world, has_backup, has_world,
        ];
        for ((r, label), en) in self.action_rects().into_iter().zip(labels).zip(enabled) {
            button(
                out,
                r,
                &label,
                r.contains(self.pointer.0, self.pointer.1),
                en,
            );
        }
        self.draw_footer(out, p);
    }

    fn draw_rows(&self, out: &mut DrawList) {
        let end = (self.scroll + VISIBLE_ROWS).min(self.worlds.len());
        for (vis, idx) in (self.scroll..end).enumerate() {
            let w = &self.worlds[idx];
            let r = self.row_rect(vis);
            let sel = idx == self.selected;
            let hover = r.contains(self.pointer.0, self.pointer.1);
            out.fill(
                r,
                if sel {
                    PANEL_LIGHT
                } else if hover {
                    SLOT_HOVER
                } else {
                    SLOT
                },
            );
            out.frame(r, PANEL_EDGE, 1.0);
            if sel && !self.is_editing() {
                draw_focus_ring(out, r);
            }
            out.text(
                r.x + 8.0,
                r.y + 7.0,
                &w.display_name,
                TEXT_SIZE,
                TEXT,
                Align::Left,
            );
            out.text(
                r.right() - 78.0,
                r.y + 7.0,
                w.health.label(),
                TEXT_SIZE,
                w.health.color(),
                Align::Right,
            );
            out.text(
                r.right() - 8.0,
                r.y + 7.0,
                crate::i18n::tr_args("ui.manage.backups", &[("n", &w.backup_count.to_string())]),
                TEXT_SIZE,
                TEXT_DIM,
                Align::Right,
            );
        }
        if self.worlds.len() > VISIBLE_ROWS {
            scrollbar(
                out,
                self.scroll_track(),
                self.scroll,
                self.worlds.len(),
                VISIBLE_ROWS,
                false,
            );
        }
    }

    fn draw_info(&self, out: &mut DrawList, p: Rect) {
        let Some(w) = self.current() else { return };
        let seed_str = w.seed.map_or_else(|| "-".to_owned(), |s| s.to_string());
        let none = crate::i18n::tr("ui.manage.none");
        let backup_str = self.current_backup().unwrap_or(&none);
        let info = crate::i18n::tr_args(
            "ui.manage.info",
            &[
                ("slug", &w.slug),
                ("seed", &seed_str),
                ("backup", backup_str),
            ],
        );
        out.text(
            p.x + PAD,
            self.info_y() + 2.0,
            info,
            TEXT_SIZE,
            TEXT_DIM,
            Align::Left,
        );
        let (prev_b, next_b) = self.backup_nav_rects();
        let has_prev = !w.backups.is_empty() && self.backup_idx > 0;
        let has_next = self.backup_idx + 1 < w.backups.len();
        button(
            out,
            prev_b,
            &crate::i18n::tr("ui.manage.prev"),
            prev_b.contains(self.pointer.0, self.pointer.1),
            has_prev,
        );
        button(
            out,
            next_b,
            &crate::i18n::tr("ui.manage.next"),
            next_b.contains(self.pointer.0, self.pointer.1),
            has_next,
        );
    }

    fn draw_footer(&self, out: &mut DrawList, p: Rect) {
        let (back, confirm, cancel) = self.footer_rects();
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        match &self.prompt {
            Prompt::None => {
                if let Some(msg) = &self.status {
                    out.text(p.x + PAD, back.y + 8.0, msg, TEXT_SIZE, ACCENT, Align::Left);
                }
                button(
                    out,
                    back,
                    &crate::i18n::tr("ui.manage.back"),
                    hover(back),
                    true,
                );
                let folder = self.folder_rect();
                button(
                    out,
                    folder,
                    &crate::i18n::tr("ui.manage.open_folder"),
                    hover(folder),
                    true,
                );
            }
            Prompt::Rename { buf } => {
                let box_r = Rect::new(
                    p.x + PAD,
                    confirm.y,
                    (confirm.x - p.x - PAD - 8.0).max(40.0),
                    28.0,
                );
                text_field(out, box_r, buf, "", true, hover(box_r));
                button(
                    out,
                    confirm,
                    &crate::i18n::tr("ui.manage.confirm_rename"),
                    hover(confirm),
                    !buf.trim().is_empty(),
                );
                button(
                    out,
                    cancel,
                    &crate::i18n::tr("ui.manage.cancel"),
                    hover(cancel),
                    true,
                );
            }
            Prompt::DeleteConfirm => {
                let name = self.current().map_or("", |w| w.display_name.as_str());
                out.text(
                    p.x + PAD,
                    confirm.y + 7.0,
                    crate::i18n::tr_args("ui.manage.confirm_delete_prompt", &[("name", name)]),
                    TEXT_SIZE,
                    WARN,
                    Align::Left,
                );
                button(
                    out,
                    confirm,
                    &crate::i18n::tr("ui.manage.confirm_delete"),
                    hover(confirm),
                    true,
                );
                button(
                    out,
                    cancel,
                    &crate::i18n::tr("ui.manage.cancel"),
                    hover(cancel),
                    true,
                );
            }
        }
    }
}
