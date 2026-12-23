//! 合成终端窗口的绘制：钢板外壳、物品网格、侧栏与悬停提示。

use mw_items::{ItemId, ItemRegistry, PlayerInv};

use super::*;
use crate::draw::{Align, Color, DrawList};
use crate::metal::{grouped, metal_panel, scrollbar, short_count, side_button, well};
use crate::widgets::tooltip_lines;

impl VaultScreen {
    pub fn draw(&self, items: &ItemRegistry, player: &PlayerInv, out: &mut DrawList) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        metal_panel(out, self.rect, &crate::i18n::tr("ui.vault.title"));
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        self.draw_search(out);
        let tab = match self.query.tab {
            VaultTab::Both => "ui.vault.tab.all",
            VaultTab::Items => "ui.vault.tab.items",
            VaultTab::Fluids => "ui.vault.tab.fluids",
        };
        let sort = match self.query.sort {
            VaultSort::Name => "ui.vault.side.name",
            VaultSort::Count => "ui.vault.side.count",
        };
        let dir = if self.query.descending {
            "ui.vault.side.desc"
        } else {
            "ui.vault.side.asc"
        };
        let glyphs = [
            crate::i18n::tr(tab),
            crate::i18n::tr(sort),
            crate::i18n::tr(dir),
        ];
        for (i, g) in glyphs.iter().enumerate() {
            let r = self.side_rect(i);
            side_button(out, r, g, hover(r), false);
        }
        let jobs = self.side_rect(JOBS_BUTTON);
        side_button(
            out,
            jobs,
            &crate::i18n::tr("ui.vault.side.jobs"),
            hover(jobs),
            false,
        );
        for i in 0..COLS * VISIBLE_ROWS {
            let r = self.cell_rect(i);
            well(out, r, hover(r) && self.row_at(i).is_some());
            if let Some(row) = self.row_at(i) {
                self.draw_row(out, items, r, row);
            }
        }
        scrollbar(out, self.track(), self.first, self.total_rows(), self.lines);
        self.draw_disks(out);
        self.draw_craft(items, out);
        self.draw_bag(items, player, out);
        if player.cursor.0.is_none() {
            self.draw_tip(items, out);
        }
        self.draw_held(items, player, out);
    }

    /// 标题栏右侧的盘占用；没有盘或盘满了用警示色。
    fn draw_disks(&self, out: &mut DrawList) {
        let d = self.disks;
        let full = d.used >= d.cap || d.kinds >= d.kinds_cap;
        let text = if d.disks == 0 {
            crate::i18n::tr("ui.vault.no_disk")
        } else {
            let (used, cap) = (grouped(d.used), grouped(d.cap));
            let (kinds, kinds_cap) = (d.kinds.to_string(), d.kinds_cap.to_string());
            let args = [
                ("used", used.as_str()),
                ("cap", cap.as_str()),
                ("kinds", kinds.as_str()),
                ("kinds_cap", kinds_cap.as_str()),
            ];
            crate::i18n::tr_args("ui.vault.disk_use", &args)
        };
        out.text(
            self.rect.x + 100.0,
            self.rect.y + 10.0,
            &text,
            TEXT_SIZE,
            if full { WARN } else { TEXT_DIM },
            Align::Left,
        );
    }

    fn draw_search(&self, out: &mut DrawList) {
        let sb = self.search_rect();
        out.fill(sb, STEEL_DARK);
        out.frame(sb, CYAN_DIM, 1.0);
        let (text, color) = if self.query.search.is_empty() {
            (crate::i18n::tr("ui.vault.search_hint"), TEXT_DIM)
        } else {
            (format!("{}_", self.query.search), CYAN)
        };
        out.text(
            sb.x + 5.0,
            sb.y + 4.0,
            &text,
            TEXT_SIZE + 1.0,
            color,
            Align::Left,
        );
    }

    fn draw_row(&self, out: &mut DrawList, items: &ItemRegistry, r: Rect, row: &VaultRow) {
        let icon = r.inset(4.0);
        if !row.fluid && (row.key as usize) < items.len() {
            let id = ItemId(row.key);
            out.item(icon, id, Color::rgb(items.get(id).color));
        } else {
            // 流体没有物品图标，画一块青色液面。
            out.fill(icon.inset(3.0), CYAN_DIM);
            out.frame(icon.inset(3.0), CYAN, 1.0);
        }
        // 流体按桶显示，不足一桶写毫升。
        let label = match (row.fluid, row.count) {
            (_, 0) if row.craftable => crate::i18n::tr("ui.vault.make"),
            (true, n) if n < BUCKET_ML => format!("{n}mL"),
            (true, n) => format!("{}B", short_count(n / BUCKET_ML)),
            (false, n) => short_count(n),
        };
        let at = (r.right() - 2.0, r.bottom() - 12.0);
        crate::widgets::count_text(out, at, &label, 10.0);
        if row.craftable {
            out.fill(Rect::new(r.x + 2.0, r.y + 2.0, 4.0, 4.0), CYAN);
        }
    }

    fn draw_tip(&self, items: &ItemRegistry, out: &mut DrawList) {
        let (x, y) = self.pointer;
        if self.craft_tip(items, out) {
            return;
        }
        if self.side_rect(JOBS_BUTTON).contains(x, y) {
            let tip = crate::i18n::tr("ui.order.title.jobs");
            tooltip_lines(out, &[&tip], x, y, self.size);
            return;
        }
        for i in 0..3 {
            if self.side_rect(i).contains(x, y) {
                let key = ["ui.vault.tip.tab", "ui.vault.tip.sort", "ui.vault.tip.dir"][i];
                tooltip_lines(out, &[&crate::i18n::tr(key)], x, y, self.size);
                return;
            }
        }
        let Some(row) = (0..COLS * self.lines)
            .find(|&i| self.cell_rect(i).contains(x, y))
            .and_then(|i| self.row_at(i))
        else {
            return;
        };
        let amount = if row.fluid {
            format!("{} mL", grouped(row.count))
        } else {
            grouped(row.count)
        };
        let stored = crate::i18n::tr_args("ui.vault.tip.stored", &[("n", &amount)]);
        // 液体不能手取，也进不了合成区。
        let hints: &[&str] = if row.fluid {
            &["ui.vault.tip.fluid"]
        } else {
            &["ui.vault.tip.take", "ui.vault.tip.pick"]
        };
        let hints: Vec<_> = hints.iter().map(|key| crate::i18n::tr(key)).collect();
        let order = crate::i18n::tr("ui.vault.tip.order");
        let mut lines = vec![row.name.as_str(), &stored];
        lines.extend(hints.iter().map(String::as_str));
        if row.craftable {
            lines.push(&order);
        }
        tooltip_lines(out, &lines, x, y, self.size);
    }
}
