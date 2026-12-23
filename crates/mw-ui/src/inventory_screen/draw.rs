//! 背包界面的绘制。

use super::figure;
use super::*;
use crate::draw::{Align, DrawList, Rect};
use crate::inventory_layout::layout;
use crate::slot_view::{draw_locks, draw_pointer, draw_slots};
use crate::slots::{Region, Target};
use crate::theme::*;
use crate::widgets::panel;

impl InventoryScreen {
    /// 绘制背包界面。
    pub fn draw(&self, data: &Data, player: &PlayerInv, out: &mut DrawList) {
        let reg = data.items;
        let l = layout(
            self.size,
            self.dim,
            player.capacity(reg),
            player.pack_slots(reg),
        );
        self.rect.set(l.rect);
        let mut view = self.panel.clone();
        view.slots = l.slots.clone();
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        panel(out, l.window, &crate::i18n::tr(self.title));
        if let Some(r) = l.pack_box {
            panel(out, r, &crate::i18n::tr("ui.inv.back"));
        }
        if let Some(r) = l.trinket_box {
            panel(out, r, &crate::i18n::tr("ui.inv.trinkets"));
        }
        if let Some(r) = l.armor_box {
            panel(out, r, &crate::i18n::tr("ui.inv.armor"));
        }
        if let Some(r) = l.figure {
            figure::draw(out, r);
        }
        out.text(
            l.arrow.0,
            l.arrow.1,
            "→",
            TITLE_SIZE,
            TEXT_DIM,
            Align::Center,
        );
        for (x, y, key) in &l.labels {
            out.text(
                *x,
                *y,
                crate::i18n::tr(key),
                TITLE_SIZE - 2.0,
                TEXT_DIM,
                Align::Left,
            );
        }
        let preview = player.grid_view(self.dim).preview(data.recipes);
        let stack_at = |t: Target| match t.region {
            Region::Player => player.inv.get(t.index),
            Region::Grid => player.grid.get(t.index),
            Region::Result => preview,
            Region::Upgrade => player.upgrades.get(t.index),
            Region::Back => player.back.get(t.index),
            Region::Off => player.off.get(t.index),
            Region::Pack => player.pack.get(t.index),
            Region::Trinket => player.trinkets.get(t.index),
            Region::Armor => player.armor.get(t.index),
            Region::Machine => None,
        };
        draw_slots(out, reg, &view, &stack_at, &|t| {
            t.region == Region::Player && t.index == player.selected
        });
        draw_locks(out, &view, &player.locked);
        figure::draw_marks(out, &view, &stack_at);
        if let Some((rect, _)) = self.focus.and_then(|i| view.slots.get(i)) {
            crate::widgets::draw_focus_ring(out, *rect);
        }
        draw_pointer(out, reg, &view, player.cursor, &stack_at, self.size);
        if player.cursor.0.is_none() {
            figure::draw_hint(out, &view, &stack_at, self.size);
        }
    }
}
