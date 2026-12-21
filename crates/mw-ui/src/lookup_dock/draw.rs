//! 查询栏的绘制。

use mw_items::{Inventory, ItemRegistry, ItemStack};

use super::{DockMode, LookupDock};
use crate::draw::{Align, DrawList, Rect};
use crate::theme::*;
use crate::widgets::{button, grid_width, panel, slot, tooltip_lines};
use crate::Data;

impl LookupDock {
    /// 画整栏；指针停在物品格上时最后叠画物品名提示。
    pub fn draw(
        &self,
        rect: Rect,
        data: &Data,
        inv: &Inventory,
        marks: &[String],
        screen: (f32, f32),
        out: &mut DrawList,
    ) {
        self.draw_body(rect, data, inv, marks, out);
        self.draw_scrollbar(rect, data.items, marks, out);
        let (x, y) = self.pointer;
        if let Some((_, id)) = self
            .cells(rect, data.items, marks)
            .into_iter()
            .find(|(r, _)| r.contains(x, y))
        {
            let lines = crate::tips::item_lines(data.items, id);
            let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
            tooltip_lines(out, &lines, x, y, screen);
        }
    }

    /// 物品格右侧的位置条，列表放得下时不画。
    fn draw_scrollbar(&self, rect: Rect, reg: &ItemRegistry, marks: &[String], out: &mut DrawList) {
        let cols = Self::cols(rect);
        let rows = Self::rows(rect);
        let total = self
            .cache
            .order(reg, &self.query, marks)
            .len()
            .div_ceil(cols);
        if total <= rows {
            return;
        }
        let h = rows as f32 * (SLOT_SIZE + SLOT_GAP) - SLOT_GAP;
        let x = rect.x + PAD + grid_width(cols) + 4.0;
        let track = Rect::new(x, rect.y + 58.0, 4.0, h);
        out.fill(track, SLOT);
        let thumb = (h * rows as f32 / total as f32).max(8.0);
        let at = (h - thumb) * self.scroll as f32 / (total - rows) as f32;
        out.fill(Rect::new(x, track.y + at, 4.0, thumb), ACCENT_DIM);
    }

    fn draw_body(
        &self,
        rect: Rect,
        data: &Data,
        inv: &Inventory,
        marks: &[String],
        out: &mut DrawList,
    ) {
        let reg = data.items;
        panel(out, rect, &crate::i18n::tr("ui.recipe.title"));
        let search_box = Self::search_box(rect);
        out.fill(search_box, SLOT);
        out.frame(
            search_box,
            if self.focus { ACCENT } else { ACCENT_DIM },
            1.0,
        );
        let (text, color) = if self.query.is_empty() {
            (crate::i18n::tr("ui.recipe.search_hint"), TEXT_DIM)
        } else {
            (self.query.clone(), TEXT)
        };
        out.text(
            search_box.x + 6.0,
            search_box.y + 6.0,
            text,
            TEXT_SIZE,
            color,
            Align::Left,
        );
        for (r, id) in self.cells(rect, reg, marks) {
            let hover = r.contains(self.pointer.0, self.pointer.1);
            slot(
                out,
                reg,
                r,
                Some(ItemStack::new(id, 1)),
                hover,
                self.selected == Some(id),
            );
            if marks.contains(&reg.get(id).key) {
                out.fill(Rect::new(r.x + 2.0, r.y + 2.0, 5.0, 5.0), ACCENT);
            }
        }
        for (i, key) in [
            "ui.lookup.tab.how",
            "ui.lookup.tab.used",
            "ui.lookup.tab.fluid",
        ]
        .iter()
        .enumerate()
        {
            let t = Self::tab(rect, i);
            let on = i == self.mode as usize || t.contains(self.pointer.0, self.pointer.1);
            button(out, t, &crate::i18n::tr(key), on, true);
        }
        let y = Self::tab(rect, 0).bottom() + 6.0;
        if self.mode == DockMode::Fluids {
            self.draw_fluids(rect, reg, y, out);
            return;
        }
        let Some(item) = self.selected else {
            out.text(
                rect.x + PAD,
                y + 4.0,
                crate::i18n::tr("ui.lookup.pick_hint"),
                TEXT_SIZE,
                TEXT_DIM,
                Align::Left,
            );
            return;
        };
        out.text(
            rect.x + PAD,
            y,
            crate::i18n::item_def_name(reg.get(item)),
            TEXT_SIZE,
            TEXT,
            Align::Left,
        );
        let Some((recipe, avail, page, total)) = self.current(data, inv) else {
            out.text(
                rect.x + PAD,
                y + 20.0,
                crate::i18n::tr("ui.recipe.none"),
                TEXT_SIZE,
                TEXT_DIM,
                Align::Left,
            );
            return;
        };
        let total = total.to_string();
        let label = crate::i18n::tr_args(
            "ui.lookup.page",
            &[("page", &(page + 1).to_string()), ("total", &total)],
        );
        out.text(
            rect.right() - PAD,
            y,
            label,
            TEXT_SIZE,
            TEXT_DIM,
            Align::Right,
        );
        crate::recipe_card::draw(
            out,
            reg,
            recipe,
            &avail,
            self.book.tier(&recipe.station),
            rect.x + PAD,
            Self::card_y(rect) - 8.0,
            rect.right() - PAD,
        );
    }
}
