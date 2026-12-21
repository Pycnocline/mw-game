//! 工艺卡编码终端的绘制。

use mw_items::{ItemId, ItemRegistry, ItemStack};

use super::*;
use crate::draw::{Align, Color, DrawList};
use crate::metal::{metal_panel, well};
use crate::widgets::{button, count_text, tooltip_lines};

pub(crate) fn icon(out: &mut DrawList, items: &ItemRegistry, r: Rect, item: u32) {
    if (item as usize) < items.len() {
        let id = ItemId(item);
        out.item(r.inset(4.0), id, Color::rgb(items.get(id).color));
    }
}

fn counted(out: &mut DrawList, items: &ItemRegistry, r: Rect, cell: PatternCell) {
    let Some((item, n)) = cell else { return };
    icon(out, items, r, item);
    if n > 1 {
        count_text(
            out,
            (r.right() - 2.0, r.bottom() - 12.0),
            &n.to_string(),
            10.0,
        );
    }
}

impl PatternScreen {
    pub fn draw(&self, items: &ItemRegistry, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        metal_panel(out, self.rect, &crate::i18n::tr("ui.pattern.title"));
        let (px, py) = self.pointer;
        let hover = |r: Rect| r.contains(px, py);
        let mode = self.mode_rect();
        let mode_key = if self.cells.processing {
            "ui.pattern.mode.process"
        } else {
            "ui.pattern.mode.craft"
        };
        button(out, mode, &crate::i18n::tr(mode_key), hover(mode), true);
        let sb = self.search_rect();
        out.fill(sb, STEEL_DARK);
        out.frame(sb, CYAN_DIM, 1.0);
        let (text, color) = if self.search.is_empty() {
            (crate::i18n::tr("ui.vault.search_hint"), TEXT_DIM)
        } else {
            (format!("{}_", self.search), CYAN)
        };
        out.text(
            sb.x + 5.0,
            sb.y + 4.0,
            &text,
            TEXT_SIZE + 1.0,
            color,
            Align::Left,
        );
        for i in 0..COLS * PICK_ROWS {
            let r = self.pick_rect(i);
            well(out, r, hover(r));
            if let Some(id) = self.found.get(self.first * COLS + i) {
                icon(out, items, r, id.0);
            }
        }
        for i in 0..9 {
            let r = self.input_rect(i);
            well(out, r, hover(r));
            counted(out, items, r, self.cells.inputs[i]);
        }
        let arrow = self.input_rect(5);
        out.text(
            arrow.right() + 20.0,
            arrow.y + 8.0,
            "→",
            TITLE_SIZE + 6.0,
            TEXT_DIM,
            Align::Left,
        );
        if self.cells.processing {
            for i in 0..3 {
                let r = self.output_rect(i);
                well(out, r, hover(r));
                counted(out, items, r, self.cells.outputs[i]);
            }
        } else {
            let r = self.output_rect(1);
            well(out, r, hover(r));
            counted(out, items, r, self.status.result);
        }
        let ready = if self.cells.processing {
            self.cells.inputs.iter().any(Option::is_some) && self.cells.outputs[0].is_some()
        } else {
            self.status.result.is_some()
        };
        let write = self.write_rect();
        let label = crate::i18n::tr("ui.pattern.write");
        button(out, write, &label, hover(write), ready);
        let clear = self.clear_rect();
        button(
            out,
            clear,
            &crate::i18n::tr("ui.pattern.clear"),
            hover(clear),
            true,
        );
        let blanks = crate::i18n::tr_args(
            "ui.pattern.blanks",
            &[("n", &self.status.blanks.to_string())],
        );
        let foot = self.rect.bottom() - PAD - 14.0;
        out.text(
            self.rect.x + PAD,
            foot,
            &blanks,
            TEXT_SIZE,
            TEXT_DIM,
            Align::Left,
        );
        out.text(
            self.rect.right() - PAD,
            foot,
            &self.status.message,
            TEXT_SIZE,
            TEXT,
            Align::Right,
        );
        if let Some(g) = self.ghost {
            icon(out, items, Rect::new(px + 2.0, py + 2.0, 28.0, 28.0), g);
        }
        self.draw_tip(items, out);
    }

    fn draw_tip(&self, items: &ItemRegistry, out: &mut DrawList) {
        let (x, y) = self.pointer;
        let item = if let Some(i) = self.hit(COLS * PICK_ROWS, |i| self.pick_rect(i)) {
            self.found.get(self.first * COLS + i).map(|id| (id.0, 1))
        } else if let Some(i) = self.hit(9, |i| self.input_rect(i)) {
            self.cells.inputs[i]
        } else if self.cells.processing {
            self.hit(3, |i| self.output_rect(i))
                .and_then(|i| self.cells.outputs[i])
        } else if self.output_rect(1).contains(x, y) {
            self.status.result
        } else {
            None
        };
        let Some((item, n)) = item.filter(|&(i, _)| (i as usize) < items.len()) else {
            return;
        };
        let lines = crate::tips::stack_lines(items, ItemStack::new(ItemId(item), n));
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        tooltip_lines(out, &refs, x, y, self.size);
    }
}
