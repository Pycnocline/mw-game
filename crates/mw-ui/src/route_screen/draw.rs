//! 调度窗口与手持请求器共用的物品格、数量和按钮。

use super::*;

impl RouteScreen {
    /// 按普通调度页或请求器页绘制。
    pub fn draw(&self, reg: &ItemRegistry, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        panel(out, self.rect, &self.title);
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        if let Some(order) = &self.order {
            self.draw_order(out, order);
            if !order.bound {
                return;
            }
        } else {
            for i in 0..self.capacity() {
                let r = self.mod_row(i);
                out.fill(r, SLOT);
                out.frame(r, PANEL_EDGE, 1.0);
                if let Some(m) = self.mods.get(i) {
                    out.text(r.x + 6.0, r.y + 3.0, m, TEXT_SIZE, TEXT, Align::Left);
                    button(out, self.del_btn(i), "x", hover(self.del_btn(i)), true);
                }
            }
        }
        let y = self.param_y();
        out.text(
            self.rect.x + PAD,
            y + 4.0,
            crate::i18n::tr_args("ui.route.amount", &[("n", &self.amount.to_string())]),
            TEXT_SIZE,
            TEXT,
            Align::Left,
        );
        for (r, step) in self.step_btns().into_iter().zip(STEPS) {
            button(out, r, &format!("{step:+}"), hover(r), true);
        }
        for (i, r) in self.cand_cells().into_iter().enumerate() {
            let stack = Some(ItemStack::new(self.candidates[i].0, 1));
            slot(out, reg, r, stack, hover(r), false);
            if self.pick == Some(i) {
                draw_focus_ring(out, r);
            }
        }
        if self.order.is_some() {
            return;
        }
        for (r, kind) in self.add_btns().into_iter().zip(ADDS) {
            let label = crate::i18n::tr(&format!("ui.route.add.{kind}"));
            button(out, r, &label, hover(r), self.mods.len() < self.capacity());
        }
        let (minus, plus) = self.kit_btns();
        out.text(
            self.rect.x + PAD,
            minus.y + 4.0,
            crate::i18n::tr_args("ui.route.kits", &[("n", &self.kits.to_string())]),
            TEXT_SIZE,
            TEXT,
            Align::Left,
        );
        button(out, minus, "-", hover(minus), true);
        button(out, plus, "+", hover(plus), true);
        self.draw_hand(out);
        let (apply, cancel) = self.bottom_btns();
        button(
            out,
            apply,
            &crate::i18n::tr("ui.label.apply"),
            hover(apply),
            true,
        );
        button(
            out,
            cancel,
            &crate::i18n::tr("ui.label.cancel"),
            hover(cancel),
            true,
        );
    }
}
