//! 配方查询页的“配方树”页：做出一件目标要做哪些配方、还差哪些原料。

use mw_items::tree::{plan, PlanError};
use mw_items::{Inventory, ItemId};

use crate::draw::{Align, DrawList};
use crate::theme::*;
use crate::Data;

/// 在 `(x, y)` 起画 `item` 的配方树汇总，右边界 `right`。
pub(crate) fn draw(out: &mut DrawList, data: &Data, inv: &Inventory, item: ItemId, x: f32, y: f32) {
    let line = |out: &mut DrawList, row: f32, text: String, color| {
        out.text(x, y + row * 18.0, text, TEXT_SIZE, color, Align::Left);
    };
    match plan(data.recipes, inv, item, 1) {
        Err(PlanError::Cycle(i)) => line(
            out,
            0.0,
            crate::i18n::tr_args(
                "ui.recipe.tree.cycle",
                &[("name", &crate::i18n::item_def_name(data.items.get(i)))],
            ),
            TEXT_DIM,
        ),
        Ok(p) => {
            let total: u32 = p.steps.iter().map(|s| s.1).sum();
            let total_s = total.to_string();
            let steps_s = p.steps.len().to_string();
            line(
                out,
                0.0,
                crate::i18n::tr_args(
                    "ui.recipe.tree.summary",
                    &[("total", &total_s), ("steps", &steps_s)],
                ),
                TEXT,
            );
            if p.shortfall.is_empty() {
                line(out, 1.0, crate::i18n::tr("ui.recipe.tree.enough"), TEXT_DIM);
            } else {
                line(
                    out,
                    1.0,
                    crate::i18n::tr("ui.recipe.tree.missing"),
                    TEXT_DIM,
                );
                for (i, s) in p.shortfall.iter().take(8).enumerate() {
                    let name = crate::i18n::item_def_name(data.items.get(s.item));
                    line(out, 2.0 + i as f32, format!("{name} × {}", s.count), TEXT);
                }
            }
        }
    }
}
