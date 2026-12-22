//! 世界管理面板的布局与绘制实现。

use super::manage::{Prompt, WorldManager, ROW_GAP, ROW_H, VISIBLE_ROWS};
use crate::draw::{Align, DrawList, Rect};
use crate::theme::*;
use crate::widgets::{button, panel};

impl WorldManager {
    fn panel_rect(&self) -> Rect {
        let w = (self.size.0 - 40.0).clamp(480.0, 680.0);
        let h = (self.size.1 - 40.0).clamp(320.0, 440.0);
        Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    pub(super) fn row_rect(&self, visible_idx: usize) -> Rect {
        let p = self.panel_rect();
        Rect::new(
            p.x + PAD,
            p.y + 32.0 + visible_idx as f32 * (ROW_H + ROW_GAP),
            p.w - 2.0 * PAD,
            ROW_H,
        )
    }

    fn info_y(&self) -> f32 {
        self.panel_rect().y + 32.0 + VISIBLE_ROWS as f32 * (ROW_H + ROW_GAP) + 6.0
    }

    pub(super) fn backup_nav_rects(&self) -> (Rect, Rect) {
        let p = self.panel_rect();
        let y = self.info_y() - 2.0;
        let btn_w = 54.0;
        let right = p.right() - PAD;
        (
            Rect::new(right - btn_w * 2.0 - 6.0, y, btn_w, 22.0),
            Rect::new(right - btn_w, y, btn_w, 22.0),
        )
    }

    pub(super) fn action_rects(&self) -> [Rect; 6] {
        let p = self.panel_rect();
        let y = self.info_y() + 28.0;
        let gap = 6.0;
        let w = (p.w - 2.0 * PAD - gap * 5.0) / 6.0;
        std::array::from_fn(|i| Rect::new(p.x + PAD + i as f32 * (w + gap), y, w, 28.0))
    }

    pub(super) fn footer_rects(&self) -> (Rect, Rect, Rect) {
        let p = self.panel_rect();
        let y = p.bottom() - PAD - 28.0;
        let back = Rect::new(p.right() - PAD - 88.0, y, 88.0, 28.0);
        let cancel = Rect::new(p.right() - PAD - 76.0, y, 76.0, 28.0);
        let confirm = Rect::new(cancel.x - 102.0, y, 96.0, 28.0);
        (back, confirm, cancel)
    }

    pub(super) fn ensure_visible(&mut self) {
        if self.selected < self.scroll {
            self.scroll = self.selected;
        } else if self.selected >= self.scroll + VISIBLE_ROWS {
            self.scroll = self.selected + 1 - VISIBLE_ROWS;
        }
    }

    /// “打开存档文件夹”按钮，在“返回”左边。
    pub(super) fn folder_rect(&self) -> Rect {
        let (back, ..) = self.footer_rects();
        Rect::new(back.x - 146.0, back.y, 140.0, back.h)
    }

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
            out.fill(r, if sel || hover { SLOT_HOVER } else { SLOT });
            out.frame(
                r,
                if sel { ACCENT } else { PANEL_EDGE },
                if sel { 2.0 } else { 1.0 },
            );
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
                let box_r = Rect::new(p.x + PAD, confirm.y, confirm.x - p.x - PAD - 8.0, 28.0);
                out.fill(box_r, SLOT);
                out.frame(box_r, ACCENT_DIM, 1.0);
                out.text(
                    box_r.x + 6.0,
                    box_r.y + 7.0,
                    format!("{buf}_"),
                    TEXT_SIZE,
                    TEXT,
                    Align::Left,
                );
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
