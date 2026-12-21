//! 查询栏的流体配方页。液体不是物品，所以单独列文字，不走物品配方表。

use mw_items::{FluidRecipe, ItemRegistry};

use super::LookupDock;
use crate::draw::{Align, DrawList, Rect};
use crate::theme::*;

/// 每行文字的高度。
const LINE: f32 = 15.0;

fn fluid_name(key: &str) -> String {
    let lang = format!("play.fluid.{key}");
    let name = crate::i18n::tr(&lang);
    if name == lang {
        key.to_owned()
    } else {
        name
    }
}

fn item_name(reg: &ItemRegistry, key: &str) -> String {
    reg.id(key).map_or_else(
        || key.to_owned(),
        |id| crate::i18n::item_def_name(reg.get(id)),
    )
}

fn station_name(reg: &ItemRegistry, station: &str) -> String {
    item_name(reg, station)
}

/// 配方卡片的正文：投入、产出各一行一项。
fn lines(reg: &ItemRegistry, r: &FluidRecipe) -> Vec<String> {
    let side = |fluids: &[(String, u32)], items: &[(String, u32)]| {
        let ml = fluids.iter().map(|(k, ml)| {
            crate::i18n::tr_args(
                "ui.lookup.fluid_ml",
                &[("name", &fluid_name(k)), ("ml", &ml.to_string())],
            )
        });
        let counted = items
            .iter()
            .map(|(k, n)| format!("{} × {n}", item_name(reg, k)));
        ml.chain(counted).collect::<Vec<_>>()
    };
    let mut out = vec![crate::i18n::tr("ui.lookup.inputs")];
    out.extend(side(&r.fluids_in, &r.items_in));
    out.push(crate::i18n::tr("ui.lookup.outputs"));
    out.extend(side(&r.fluids_out, &r.items_out));
    out
}

impl LookupDock {
    /// 选中了物品就看用到或产出它的配方，否则按搜索词匹配站名、液体名和物品名。
    fn fluid_matches(&self, reg: &ItemRegistry, r: &FluidRecipe) -> bool {
        if let Some(id) = self.selected {
            let key = &reg.get(id).key;
            return r.items_in.iter().chain(&r.items_out).any(|(k, _)| k == key);
        }
        let q = self.query.trim().to_lowercase();
        if q.is_empty() {
            return true;
        }
        let fluids = r.fluids_in.iter().chain(&r.fluids_out);
        let items = r.items_in.iter().chain(&r.items_out);
        station_name(reg, &r.station).to_lowercase().contains(&q)
            || fluids
                .map(|(k, _)| fluid_name(k))
                .chain(items.map(|(k, _)| item_name(reg, k)))
                .any(|n| n.to_lowercase().contains(&q))
    }

    pub(super) fn draw_fluids(&self, rect: Rect, reg: &ItemRegistry, y: f32, out: &mut DrawList) {
        let x = rect.x + PAD;
        let mut text = |y: f32, s: String, color| {
            out.text(x, y, s, TEXT_SIZE, color, Align::Left);
        };
        let list: Vec<&FluidRecipe> = self
            .book
            .fluids()
            .iter()
            .filter(|r| self.fluid_matches(reg, r))
            .collect();
        let Some(last) = list.len().checked_sub(1) else {
            text(y, crate::i18n::tr("ui.recipe.none"), TEXT_DIM);
            return;
        };
        // 页号点到头就回到第一条。
        let page = self.page % (last + 1);
        let r = list[page];
        let total = list.len().to_string();
        let label = crate::i18n::tr_args(
            "ui.lookup.page",
            &[("page", &(page + 1).to_string()), ("total", &total)],
        );
        text(y, label, TEXT_DIM);
        let mut station = station_name(reg, &r.station);
        if let Some(tier) = self.book.tier(&r.station) {
            station = crate::i18n::tr_args(
                "ui.lookup.station_tier",
                &[("station", &station), ("tier", &tier.to_string())],
            );
        }
        text(y + LINE + 2.0, station, ACCENT);
        let mut at = y + 2.0 * LINE + 4.0;
        for line in lines(reg, r) {
            text(at, line, TEXT);
            at += LINE;
        }
        let sec = r.time_ms as f32 / 1000.0;
        let cost = crate::i18n::tr_args(
            "ui.recipe.process",
            &[
                ("sec", &format!("{sec:.1}")),
                ("energy", &r.energy.to_string()),
                ("power", &crate::recipe_card::power(r.energy, r.time_ms)),
            ],
        );
        text(at + 2.0, cost, TEXT_DIM);
    }
}
