//! 查询栏的绘制：没有底板，图标直接铺在变暗的画面上。

use mw_items::{ItemRegistry, ItemStack};

use super::{LookupDock, Placement};
use crate::draw::{Align, Color, DrawList, Rect};
use crate::pixel::{arrow, raised, RAISED};
use crate::skin::INK;
use crate::theme::*;
use crate::widgets::{durability_bar, tooltip_lines};

fn key_button(out: &mut DrawList, r: Rect, hover: bool) {
    raised(out, r, RAISED);
    if hover {
        out.frame(r.inset(2.0), Color::rgb(0x5a6bc0), 2.0);
    }
}

impl LookupDock {
    /// 画整栏（不含提示框，见 [`LookupDock::draw_tip`]）。
    pub(crate) fn draw(
        &self,
        place: Placement,
        reg: &ItemRegistry,
        marks: &[String],
        out: &mut DrawList,
    ) {
        let (rect, over) = (place.rect, |r: Rect| {
            r.contains(self.pointer.0, self.pointer.1)
        });
        let pages = self.pages(rect, reg, marks);
        let (prev, next) = Self::arrows(rect);
        for (b, right) in [(prev, false), (next, true)] {
            key_button(out, b, over(b));
            arrow(out, b, right, INK);
        }
        let page = format!("{}/{pages}", self.page.min(pages - 1) + 1);
        out.plain_text(
            rect.x + rect.w / 2.0,
            rect.y + 6.0,
            page,
            TITLE_SIZE,
            TEXT,
            Align::Center,
        );
        for (r, id) in self.cells(rect, reg, marks) {
            if over(r) {
                out.fill(r, Color(255, 255, 255, 60));
            }
            let stack = ItemStack::new(id, 1);
            out.item(r.inset(3.0), id, Color::rgb(reg.get(id).color));
            durability_bar(out, reg, r, stack);
            if marks.contains(&reg.get(id).key) {
                out.fill(Rect::new(r.x + 2.0, r.y + 2.0, 5.0, 5.0), ACCENT);
            }
        }
        let search = Self::search_box(rect, place.mark);
        out.fill(search, Color::rgb(0x0b0e11));
        let edge = if self.focus {
            Color::rgb(0xf4f5f7)
        } else {
            Color::rgb(0x8b8f99)
        };
        out.frame(search, edge, 2.0);
        let (text, color) = if self.query.is_empty() {
            (crate::i18n::tr("ui.recipe.search_hint"), TEXT_DIM)
        } else {
            (self.query.clone(), TEXT)
        };
        out.plain_text(
            search.x + 6.0,
            search.y + 6.0,
            text,
            TEXT_SIZE,
            color,
            Align::Left,
        );
        let fluids = Self::fluids_button(rect);
        key_button(out, fluids, over(fluids));
        // 一滴液体。
        let (cx, cy) = (fluids.x + fluids.w / 2.0, fluids.y + 6.0);
        for (i, half) in [1.0, 2.0, 3.0, 4.0, 4.0, 3.0].into_iter().enumerate() {
            let line = Rect::new(cx - half, cy + 2.0 * i as f32, 2.0 * half, 2.0);
            out.fill(line, Color::rgb(0x2f6fd0));
        }
        let mark = place.mark;
        key_button(out, mark, over(mark) || self.only_marks);
        // 书签：下端开叉的长条。
        let ribbon = if self.only_marks { ACCENT } else { INK };
        let (x, y) = (mark.x + 7.0, mark.y + 5.0);
        out.fill(Rect::new(x, y, 10.0, 10.0), ribbon);
        out.fill(Rect::new(x, y + 10.0, 4.0, 4.0), ribbon);
        out.fill(Rect::new(x + 6.0, y + 10.0, 4.0, 4.0), ribbon);
    }

    /// 指针下的物品或按钮的提示。
    pub(crate) fn draw_tip(
        &self,
        place: Placement,
        reg: &ItemRegistry,
        marks: &[String],
        screen: (f32, f32),
        out: &mut DrawList,
    ) {
        let (x, y) = self.pointer;
        let lines = if Self::fluids_button(place.rect).contains(x, y) {
            vec![crate::i18n::tr("ui.lookup.all_fluids")]
        } else if place.mark.contains(x, y) {
            vec![crate::i18n::tr("ui.lookup.bookmarks")]
        } else if let Some((_, id)) = self
            .cells(place.rect, reg, marks)
            .into_iter()
            .find(|(r, _)| r.contains(x, y))
        {
            crate::tips::sourced_lines(reg, id)
        } else {
            return;
        };
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        tooltip_lines(out, &lines, x, y, screen);
    }
}
