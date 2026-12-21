//! 查询栏的绘制。

use mw_items::lookup::{how_to_make, used_for};
use mw_items::{Inventory, ItemStack};

use super::{DockMode, LookupDock};
use crate::draw::{Align, DrawList, Rect};
use crate::theme::*;
use crate::widgets::{button, panel, slot};
use crate::Data;

impl LookupDock {
    pub fn draw(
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
        for (i, key) in ["ui.recipe.tab.how", "ui.recipe.tab.used"]
            .iter()
            .enumerate()
        {
            let t = Self::tab(rect, i);
            let on = i == self.mode as usize || t.contains(self.pointer.0, self.pointer.1);
            button(out, t, &crate::i18n::tr(key), on, true);
        }
        let y = Self::tab(rect, 0).bottom() + 6.0;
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
        let list = match self.mode {
            DockMode::HowToMake => how_to_make(data.recipes, item, inv),
            DockMode::UsedFor => used_for(data.recipes, item, inv),
        };
        if list.is_empty() {
            out.text(
                rect.x + PAD,
                y + 20.0,
                crate::i18n::tr("ui.recipe.none"),
                TEXT_SIZE,
                TEXT_DIM,
                Align::Left,
            );
            return;
        }
        let page = self.page.min(list.len() - 1);
        let total = list.len().to_string();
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
        let (recipe, avail) = &list[page];
        crate::recipe_card::draw(
            out,
            reg,
            recipe,
            avail,
            rect.x + PAD,
            Self::card_y(rect) - 8.0,
            rect.right() - PAD,
        );
    }
}
