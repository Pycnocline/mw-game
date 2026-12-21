//! 配方卡片：制作地点、材料、成品，以及加工配方的耗时和能量。

use mw_items::lookup::Availability;
use mw_items::{ItemRegistry, Kind, Recipe};

use crate::draw::{Align, DrawList, Rect};
use crate::theme::*;
use crate::widgets::slot;

/// 加工配方的功率：整批能量除以耗时（秒）。
pub(crate) fn power(energy: u32, time_ms: u32) -> String {
    if time_ms == 0 {
        return "0".into();
    }
    let p = f64::from(energy) * 1000.0 / f64::from(time_ms);
    if (p - p.round()).abs() < 0.05 {
        format!("{p:.0}")
    } else {
        format!("{p:.1}")
    }
}

/// 在 (x, y) 处绘制，成品格靠 `right` 对齐。`tier` 是能跑它的最低机器等级。
#[allow(clippy::too_many_arguments)]
pub fn draw(
    out: &mut DrawList,
    reg: &ItemRegistry,
    r: &Recipe,
    avail: &Availability,
    tier: Option<u8>,
    x: f32,
    y: f32,
    right: f32,
) {
    let station = reg.id(&r.station).map_or(
        match r.station.as_str() {
            "hand" => crate::i18n::tr("ui.recipe.station.hand"),
            "workbench" => crate::i18n::tr("ui.recipe.station.workbench"),
            other => other.to_string(),
        },
        |id| crate::i18n::item_def_name(reg.get(id)),
    );
    let station = match tier {
        Some(t) => crate::i18n::tr_args(
            "ui.lookup.station_tier",
            &[("station", &station), ("tier", &t.to_string())],
        ),
        None => station,
    };
    out.text(x, y, station, TEXT_SIZE, ACCENT, Align::Left);
    let (label, color) = if avail.craftable {
        (crate::i18n::tr("ui.recipe.avail.ok"), GOOD)
    } else {
        (crate::i18n::tr("ui.recipe.avail.missing"), WARN)
    };
    out.text(right, y, label, TEXT_SIZE, color, Align::Right);
    let step = SLOT_SIZE + SLOT_GAP;
    // 卡片窄时每行少排几格，给箭头和成品留位置。
    let per_row = (((right - x - SLOT_SIZE - 16.0) / step).floor() as usize).clamp(1, 4);
    let needs = r.ingredients();
    let rows = needs.len().div_ceil(per_row).max(1);
    for (i, need) in needs.iter().enumerate() {
        let rect = Rect::new(
            x + (i % per_row) as f32 * step,
            y + 20.0 + (i / per_row) as f32 * step,
            SLOT_SIZE,
            SLOT_SIZE,
        );
        slot(out, reg, rect, Some(*need), false, false);
        if avail.missing.iter().any(|m| m.item == need.item) {
            out.frame(rect, WARN, 2.0);
        }
    }
    let out_rect = Rect::new(right - SLOT_SIZE, y + 20.0, SLOT_SIZE, SLOT_SIZE);
    out.text(
        out_rect.x - 14.0,
        out_rect.y + 10.0,
        "→",
        TITLE_SIZE,
        TEXT_DIM,
        Align::Center,
    );
    slot(out, reg, out_rect, Some(r.output), false, false);
    if let Kind::Process {
        time_ms, energy, ..
    } = &r.kind
    {
        let sec = format!("{:.1}", *time_ms as f32 / 1000.0);
        let energy_s = energy.to_string();
        let watts = power(*energy, *time_ms);
        let line = crate::i18n::tr_args(
            "ui.recipe.process",
            &[("sec", &sec), ("energy", &energy_s), ("power", &watts)],
        );
        out.text(
            x,
            y + 20.0 + rows as f32 * step + 4.0,
            line,
            TEXT_SIZE,
            TEXT_DIM,
            Align::Left,
        );
    }
}
