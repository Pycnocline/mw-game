//! 配方窗口的悬停提示。

use mw_items::ItemRegistry;

use super::events::Hit;
use super::names::{fluid_name, station_name};
use super::{Cell, Page, RecipeWindow};
use crate::draw::{DrawList, Rect};
use crate::inventory_screen::fill::FillState;

impl RecipeWindow {
    /// 指针下页签、格子或按钮的提示。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_tip(
        &self,
        reg: &ItemRegistry,
        area: Rect,
        page: &Page,
        fill: &[Option<FillState>],
        pointer: (f32, f32),
        screen: (f32, f32),
        out: &mut DrawList,
    ) {
        let lines = match self.hit(area, page, pointer) {
            Some(Hit::Tab(i)) => page
                .categories
                .get(i)
                .map(|s| vec![station_name(reg, s)])
                .unwrap_or_default(),
            Some(Hit::Cell(Cell::Item { stack, .. })) => {
                crate::tips::sourced_lines(reg, stack.item)
            }
            Some(Hit::Cell(Cell::Fluid { key, ml })) => vec![
                crate::i18n::tr_args(
                    "ui.lookup.fluid_ml",
                    &[("name", &fluid_name(&key)), ("ml", &ml.to_string())],
                ),
                crate::i18n::tr("ui.tips.source"),
            ],
            Some(Hit::Plus(i)) => {
                let Some(Some(state)) = fill.get(i) else {
                    return;
                };
                let key = match state {
                    FillState::NeedsBench => "ui.lookup.fill_bench",
                    _ => "ui.lookup.fill",
                };
                vec![crate::i18n::tr(key)]
            }
            _ => return,
        };
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        crate::widgets::tooltip_lines(out, &lines, pointer.0, pointer.1, screen);
    }
}
