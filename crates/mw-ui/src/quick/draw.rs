//! 弹出页的布局与绘制。

use super::{Mode, QuickScreen, LIST_ROWS, WHEEL_PAGES, WHEEL_SLOTS};
use crate::draw::{Align, DrawList, Rect};
use crate::theme::*;
use crate::widgets::{draw_focus_ring, panel};

const CELL_W: f32 = 96.0;
const CELL_H: f32 = 30.0;
const LIST_W: f32 = 320.0;
const ROW: f32 = 22.0;
/// 指针离中心不到这个距离时不选任何格。
const DEADZONE: f32 = 26.0;

impl QuickScreen {
    fn center(&self) -> (f32, f32) {
        ((self.size.0 / 2.0).floor(), (self.size.1 / 2.0).floor())
    }

    /// 轮盘第 `i` 格：从正上方起顺时针。
    pub(super) fn wheel_cell(&self, i: usize) -> Rect {
        let (cx, cy) = self.center();
        let angle = i as f32 / WHEEL_SLOTS as f32 * std::f32::consts::TAU;
        let (rx, ry) = (CELL_W * 1.45, CELL_H * 3.0);
        Rect::new(
            (cx + angle.sin() * rx - CELL_W / 2.0).floor(),
            (cy - angle.cos() * ry - CELL_H / 2.0).floor(),
            CELL_W,
            CELL_H,
        )
    }

    /// 指针方向上的格子；按方向算，不必停在格子里。
    pub(super) fn wheel_at(&self) -> Option<usize> {
        let (x, y) = self.pointer?;
        let (cx, cy) = self.center();
        let (dx, dy) = (x - cx, y - cy);
        if dx.hypot(dy) < DEADZONE {
            return None;
        }
        let turn = dx.atan2(-dy) / std::f32::consts::TAU;
        let i = (turn * WHEEL_SLOTS as f32).round() as i32;
        Some(i.rem_euclid(WHEEL_SLOTS as i32) as usize)
    }

    fn list_panel(&self) -> Rect {
        let rows = if self.mode == Mode::Menu {
            self.entries.len().clamp(1, LIST_ROWS)
        } else {
            LIST_ROWS
        };
        let top = if self.typing() { 52.0 } else { 26.0 };
        let h = top + rows as f32 * ROW + 8.0;
        let w = LIST_W.min(self.size.0 - 8.0);
        Rect::new(
            ((self.size.0 - w) / 2.0).floor(),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    /// 列表可见的第一项序号与各可见行的矩形。
    pub(super) fn list_rows(&self) -> (usize, Vec<Rect>) {
        let p = self.list_panel();
        let total = self.matches().len();
        let start = self.cursor.saturating_sub(LIST_ROWS - 1);
        let top = if self.typing() { 52.0 } else { 26.0 };
        let rects = (0..total.saturating_sub(start).min(LIST_ROWS))
            .map(|i| {
                Rect::new(
                    p.x + PAD,
                    p.y + top + i as f32 * ROW,
                    p.w - 2.0 * PAD,
                    ROW - 2.0,
                )
            })
            .collect();
        (start, rects)
    }

    /// 画整页。
    pub fn draw(&self, out: &mut DrawList) {
        if self.mode == Mode::Wheel {
            self.draw_wheel(out);
        } else {
            self.draw_list(out);
        }
    }

    fn draw_wheel(&self, out: &mut DrawList) {
        let hover = self.wheel_at();
        for i in 0..WHEEL_SLOTS {
            let r = self.wheel_cell(i);
            let slot = self.page * WHEEL_SLOTS + i;
            out.fill(r, if hover == Some(i) { SLOT_HOVER } else { PANEL });
            out.frame(r, PANEL_EDGE, 2.0);
            let (label, color) = match self.slot_entry(slot) {
                Some(e) => (e.label.clone(), TEXT),
                None => (crate::i18n::tr("key.wheel.empty"), TEXT_DIM),
            };
            let y = r.y + (r.h - TEXT_SIZE) / 2.0;
            out.text(r.x + r.w / 2.0, y, label, TEXT_SIZE, color, Align::Center);
            if hover == Some(i) {
                draw_focus_ring(out, r);
            }
        }
        let (cx, cy) = self.center();
        let page = format!("{} / {}", self.page + 1, WHEEL_PAGES);
        out.text(cx, cy - 28.0, page, TITLE_SIZE, ACCENT, Align::Center);
        let help = crate::i18n::tr("key.wheel.help");
        out.text(cx, cy + 14.0, help, TEXT_SIZE, TEXT_DIM, Align::Center);
    }

    fn draw_list(&self, out: &mut DrawList) {
        let p = self.list_panel();
        panel(out, p, &self.title);
        if self.typing() {
            let field = Rect::new(p.x + PAD, p.y + 26.0, p.w - 2.0 * PAD, 20.0);
            out.fill(field, SLOT);
            out.frame(field, ACCENT, 1.0);
            let text = format!("{}_", self.query);
            out.text(
                field.x + 6.0,
                field.y + 4.0,
                text,
                TEXT_SIZE,
                TEXT,
                Align::Left,
            );
        }
        let found = self.matches();
        if found.is_empty() {
            let msg = crate::i18n::tr("key.page.empty");
            out.text(
                p.x + p.w / 2.0,
                p.y + 60.0,
                msg,
                TEXT_SIZE,
                TEXT_DIM,
                Align::Center,
            );
        }
        let (start, rects) = self.list_rows();
        for (line, r) in rects.into_iter().enumerate() {
            let e = found[start + line];
            if start + line == self.cursor {
                out.fill(r, SLOT_HOVER);
                out.frame(r, ACCENT, 1.0);
            }
            // 交互菜单可以按数字键直接选。
            let label = if self.mode == Mode::Menu {
                format!("{}  {}", start + line + 1, e.label)
            } else {
                e.label.clone()
            };
            out.text(r.x + 6.0, r.y + 4.0, label, TEXT_SIZE, TEXT, Align::Left);
            let hint = e.hint.clone();
            out.text(
                r.right() - 6.0,
                r.y + 4.0,
                hint,
                TEXT_SIZE,
                TEXT_DIM,
                Align::Right,
            );
        }
    }
}
