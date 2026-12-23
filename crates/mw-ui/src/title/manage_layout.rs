//! 世界管理面板的自适应布局几何（含小屏/手机安全宽度裁剪）。

use super::manage::{WorldManager, ROW_GAP, ROW_H, VISIBLE_ROWS};
use crate::draw::Rect;
use crate::theme::PAD;

impl WorldManager {
    pub(super) fn panel_rect(&self) -> Rect {
        let max_w = self.size.0.max(120.0);
        let max_h = self.size.1.max(200.0);
        let w = (self.size.0 - 24.0).clamp(240.0, 680.0).min(max_w);
        let h = (self.size.1 - 24.0).clamp(280.0, 440.0).min(max_h);
        Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    fn bar_space(&self) -> f32 {
        if self.worlds.len() > VISIBLE_ROWS {
            10.0
        } else {
            0.0
        }
    }

    pub(super) fn row_rect(&self, visible_idx: usize) -> Rect {
        let p = self.panel_rect();
        Rect::new(
            p.x + PAD,
            p.y + 32.0 + visible_idx as f32 * (ROW_H + ROW_GAP),
            (p.w - 2.0 * PAD - self.bar_space()).max(120.0),
            ROW_H,
        )
    }

    pub(super) fn scroll_track(&self) -> Rect {
        let p = self.panel_rect();
        let h = VISIBLE_ROWS as f32 * (ROW_H + ROW_GAP) - ROW_GAP;
        Rect::new(p.right() - PAD - 6.0, p.y + 32.0, 6.0, h)
    }

    pub(super) fn info_y(&self) -> f32 {
        self.panel_rect().y + 32.0 + VISIBLE_ROWS as f32 * (ROW_H + ROW_GAP) + 6.0
    }

    pub(super) fn backup_nav_rects(&self) -> (Rect, Rect) {
        let p = self.panel_rect();
        let y = self.info_y() - 2.0;
        let btn_w = ((p.w - 2.0 * PAD - 12.0) / 4.0).clamp(36.0, 54.0);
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
        let w = ((p.w - 2.0 * PAD - gap * 5.0) / 6.0).max(24.0);
        std::array::from_fn(|i| Rect::new(p.x + PAD + i as f32 * (w + gap), y, w, 28.0))
    }

    pub(super) fn footer_rects(&self) -> (Rect, Rect, Rect) {
        let p = self.panel_rect();
        let y = p.bottom() - PAD - 28.0;
        let back_w = 88.0f32.min((p.w - 2.0 * PAD) * 0.4);
        let cancel_w = 76.0f32.min((p.w - 2.0 * PAD) * 0.35);
        let confirm_w = 96.0f32.min((p.w - 2.0 * PAD - cancel_w - 6.0).max(48.0));
        let back = Rect::new(p.right() - PAD - back_w, y, back_w, 28.0);
        let cancel = Rect::new(p.right() - PAD - cancel_w, y, cancel_w, 28.0);
        let confirm = Rect::new(cancel.x - confirm_w - 6.0, y, confirm_w, 28.0);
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
        let p = self.panel_rect();
        let (back, ..) = self.footer_rects();
        let room = (back.x - (p.x + PAD) - 6.0).max(60.0);
        let w = 140.0f32.min(room);
        Rect::new(back.x - w - 6.0, back.y, w, back.h)
    }
}
