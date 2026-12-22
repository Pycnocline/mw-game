//! 下单窗口的绘制。

use mw_items::ItemRegistry;

use super::*;
use crate::draw::{Align, DrawList};
use crate::metal::{grouped, metal_panel, scrollbar, well};
use crate::pattern_screen::draw::icon;
use crate::widgets::{button, tooltip_lines};

fn name(items: &ItemRegistry, item: u32) -> String {
    let known = ((item as usize) < items.len()).then(|| {
        let stack = mw_items::ItemStack::new(mw_items::ItemId(item), 1);
        crate::tips::stack_lines(items, stack).into_iter().next()
    });
    known.flatten().unwrap_or_else(|| format!("#{item}"))
}

impl OrderScreen {
    pub fn draw(&self, items: &ItemRegistry, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        let title = match &self.page {
            OrderPage::Amount => "ui.order.title.amount",
            OrderPage::Plan { .. } => "ui.order.title.plan",
            OrderPage::Jobs(_) => "ui.order.title.jobs",
        };
        metal_panel(out, self.rect, &crate::i18n::tr(title));
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        let back = self.back_rect();
        let back_key = match &self.page {
            OrderPage::Amount => "ui.order.cancel",
            OrderPage::Plan { .. } => "ui.order.back",
            OrderPage::Jobs(_) => "ui.order.close",
        };
        button(out, back, &crate::i18n::tr(back_key), hover(back), true);
        match &self.page {
            OrderPage::Amount => self.draw_amount(items, out),
            OrderPage::Plan { lines, ready } => self.draw_plan(items, lines, *ready, out),
            OrderPage::Jobs(lines) => self.draw_jobs(items, lines, out),
        }
        if self.rows() > VISIBLE {
            let top = self.row_rect(0);
            let track = Rect::new(top.right() + 2.0, top.y, 6.0, VISIBLE as f32 * ROW - 4.0);
            scrollbar(out, track, self.first, self.rows(), VISIBLE);
        }
    }

    fn draw_amount(&self, items: &ItemRegistry, out: &mut DrawList) {
        let (px, py) = self.pointer;
        let hover = |r: Rect| r.contains(px, py);
        for i in 0..8 {
            let r = self.step_rect(i);
            let sign = if i < 4 { "−" } else { "+" };
            button(out, r, &format!("{sign}{}", STEPS[i % 4]), hover(r), true);
        }
        let item = Rect::new(self.rect.x + 24.0, self.rect.y + 82.0, SLOT_SIZE, SLOT_SIZE);
        well(out, item, false);
        icon(out, items, item, self.item);
        let input = self.input_rect();
        out.fill(input, STEEL_DARK);
        out.frame(input, CYAN_DIM, 1.0);
        out.text(
            input.x + 8.0,
            input.y + 6.0,
            format!("{}_", self.amount),
            TITLE_SIZE,
            CYAN,
            Align::Left,
        );
        out.text(
            self.rect.x + PAD,
            self.rect.y + 168.0,
            name(items, self.item),
            TEXT_SIZE,
            TEXT,
            Align::Left,
        );
        let next = self.confirm_rect();
        button(
            out,
            next,
            &crate::i18n::tr("ui.order.next"),
            hover(next),
            true,
        );
        let keep = self.keep_rect();
        button(
            out,
            keep,
            &crate::i18n::tr("ui.order.keep"),
            hover(keep),
            true,
        );
        if hover(item) {
            tooltip_lines(out, &[&name(items, self.item)], px, py, self.size);
        }
    }

    fn row_base(&self, items: &ItemRegistry, row: usize, item: u32, out: &mut DrawList) -> Rect {
        let r = self.row_rect(row);
        well(out, r, false);
        let slot = Rect::new(r.x + 2.0, r.y, SLOT_SIZE, SLOT_SIZE);
        icon(out, items, slot, item);
        out.text(
            r.x + 44.0,
            r.y + 4.0,
            name(items, item),
            TEXT_SIZE,
            TEXT,
            Align::Left,
        );
        r
    }

    fn draw_plan(&self, items: &ItemRegistry, lines: &[PlanLine], ready: bool, out: &mut DrawList) {
        for (row, l) in lines.iter().skip(self.first).take(VISIBLE).enumerate() {
            let r = self.row_base(items, row, l.item, out);
            let parts = [
                ("ui.order.plan.used", l.used, TEXT_DIM),
                ("ui.order.plan.missing", l.missing, WARN),
                ("ui.order.plan.made", l.made, GOOD),
            ];
            let mut x = r.x + 44.0;
            for (key, n, color) in parts {
                if n == 0 {
                    continue;
                }
                let text = crate::i18n::tr_args(key, &[("n", &grouped(n))]);
                out.text(x, r.y + 20.0, &text, TEXT_SIZE, color, Align::Left);
                x += 92.0;
            }
        }
        let start = self.confirm_rect();
        let hover = start.contains(self.pointer.0, self.pointer.1);
        button(out, start, &crate::i18n::tr("ui.order.start"), hover, ready);
        if !ready {
            out.text(
                self.rect.x + self.rect.w / 2.0,
                start.y - 18.0,
                crate::i18n::tr("ui.order.plan.short"),
                TEXT_SIZE,
                WARN,
                Align::Center,
            );
        }
    }

    fn draw_jobs(&self, items: &ItemRegistry, lines: &[OrderLine], out: &mut DrawList) {
        if lines.is_empty() {
            out.text(
                self.rect.x + self.rect.w / 2.0,
                self.rect.y + 100.0,
                crate::i18n::tr("ui.order.none"),
                TEXT_SIZE,
                TEXT_DIM,
                Align::Center,
            );
        }
        for (row, l) in lines.iter().skip(self.first).take(VISIBLE).enumerate() {
            let r = self.row_base(items, row, l.item, out);
            let progress = format!("×{}  {}/{}", l.qty, l.done, l.total);
            out.text(
                r.x + 44.0,
                r.y + 20.0,
                &progress,
                TEXT_SIZE,
                TEXT_DIM,
                Align::Left,
            );
            let color = if l.stuck { WARN } else { GOOD };
            out.text(
                r.right() - 70.0,
                r.y + 20.0,
                &l.status,
                TEXT_SIZE,
                color,
                Align::Right,
            );
            let b = self.cancel_rect(row);
            let hover = b.contains(self.pointer.0, self.pointer.1);
            button(out, b, &l.action, hover, true);
        }
    }
}
