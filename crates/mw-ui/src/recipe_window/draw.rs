//! 配方窗口的绘制。

use mw_items::{ItemRegistry, ItemStack};

use super::layout::{layout, CardPlace, Layout};
use super::names::{fluid_color, fluid_name, station_item, station_name};
use super::{Card, Cell, Page};
use crate::draw::{Align, Color, DrawList, Rect};
use crate::inventory_screen::fill::FillState;
use crate::pixel::{arrow, raised, sunken, ART, RAISED, SUNKEN};
use crate::theme::*;
use crate::widgets::{button_state, count_label, durability_bar, ButtonState};

fn hover_wash(out: &DrawList) -> Color {
    out.look
        .palette()
        .map_or(SLOT_HOVER.with_alpha(150), |p| p.well_hover.with_alpha(150))
}

fn surface(out: &mut DrawList, r: Rect) {
    if out.look.palette().is_some() {
        raised(out, r, RAISED);
    } else {
        out.fill(r, PANEL);
        out.frame(r, PANEL_EDGE, 2.0);
        out.frame(r.inset(2.0), PANEL_LIGHT, 1.0);
    }
}

fn item_icon(out: &mut DrawList, reg: &ItemRegistry, r: Rect, s: ItemStack) {
    out.item(r.inset(3.0), s.item, Color::rgb(reg.get(s.item).color));
    durability_bar(out, reg, r, s);
    count_label(out, r, s.count);
}

fn cell(out: &mut DrawList, reg: &ItemRegistry, r: Rect, c: &Cell, hover: bool) {
    if out.look.palette().is_some() {
        sunken(out, r, SUNKEN);
    } else {
        out.fill(r, SLOT);
        out.frame(r, PANEL_EDGE, 1.0);
    }
    match c {
        Cell::Empty => {}
        Cell::Item { stack, missing } => {
            if *missing {
                let tint = out.look.text(WARN).with_alpha(90);
                out.fill(r.inset(ART), tint);
            }
            item_icon(out, reg, r, *stack);
        }
        Cell::Fluid { key, ml } => {
            out.fill(r.inset(2.0 * ART), fluid_color(key));
            let first: String = fluid_name(key).chars().take(1).collect();
            out.text(
                r.x + r.w / 2.0,
                r.y + 6.0,
                first,
                TEXT_SIZE,
                TEXT,
                Align::Center,
            );
            out.text(
                r.right() - 2.0,
                r.bottom() - 12.0,
                ml.to_string(),
                TEXT_SIZE - 3.0,
                TEXT,
                Align::Right,
            );
        }
    }
    if hover && *c != Cell::Empty {
        out.fill(r.inset(ART), hover_wash(out));
        out.frame(r, ACCENT, 1.0);
    }
}

fn win_button(out: &mut DrawList, r: Rect, hover: bool, enabled: bool) {
    let state = ButtonState {
        hover,
        enabled,
        ..ButtonState::default()
    };
    button_state(out, r, "", state);
}

fn step_row(out: &mut DrawList, row: (Rect, Rect), label: &str, pointer: (f32, f32)) {
    let (l, r) = row;
    let strip = Rect::new(l.right() + 4.0, l.y, r.x - l.right() - 8.0, l.h);
    out.fill(strip, PANEL_LIGHT);
    let fg = out.look.text(TEXT);
    for (b, right) in [(l, false), (r, true)] {
        win_button(out, b, b.contains(pointer.0, pointer.1), true);
        arrow(out, b, right, fg);
    }
    out.text(
        strip.x + strip.w / 2.0,
        strip.y + 3.0,
        label,
        TEXT_SIZE,
        TEXT,
        Align::Center,
    );
}

fn tabs(out: &mut DrawList, reg: &ItemRegistry, l: &Layout, page: &Page, pointer: (f32, f32)) {
    for &(i, r) in &l.tabs {
        let station = &page.categories[i];
        let on = i == page.category;
        // 选中的页签高一点，和窗口连在一起。
        let tab = Rect::new(r.x, r.y + if on { 0.0 } else { 3.0 }, r.w, r.h);
        if out.look.palette().is_some() {
            raised(out, tab, RAISED);
            if !on {
                out.fill(tab.inset(2.0 * ART), PANEL_LIGHT);
            }
        } else {
            out.fill(tab, if on { PANEL_LIGHT } else { SLOT });
            out.frame(tab, if on { ACCENT } else { PANEL_EDGE }, 1.0);
        }
        if on {
            out.fill(Rect::new(tab.x, tab.y, tab.w, ART), ACCENT);
        }
        let side = (tab.w - 6.0).min(22.0);
        let icon = Rect::new(tab.x + (tab.w - side) / 2.0, tab.y + 5.0, side, side);
        match station_item(reg, station) {
            Some(id) => out.item(icon, id, Color::rgb(reg.get(id).color)),
            None => {
                let first: String = station_name(reg, station).chars().take(1).collect();
                out.text(
                    tab.x + tab.w / 2.0,
                    tab.y + 8.0,
                    first,
                    TEXT_SIZE,
                    TEXT,
                    Align::Center,
                );
            }
        }
        if !on && tab.contains(pointer.0, pointer.1) {
            out.fill(tab.inset(ART), hover_wash(out));
            out.frame(tab, ACCENT, 1.0);
        }
    }
}

fn recipe_card(
    out: &mut DrawList,
    reg: &ItemRegistry,
    place: &CardPlace,
    card: &Card,
    pointer: (f32, f32),
) {
    surface(out, place.rect);
    let a = place.arrow;
    let arrow_c = out.look.text(TEXT_DIM);
    out.fill(
        Rect::new(a.x, a.y + a.h / 2.0 - 4.0, a.w - 10.0, 8.0),
        arrow_c,
    );
    let head = Rect::new(a.right() - 12.0, a.y, 12.0, a.h);
    arrow(out, head, true, arrow_c);
    for (r, c) in &place.cells {
        cell(out, reg, *r, c, r.contains(pointer.0, pointer.1));
    }
    let right = place.rect.right() - 8.0;
    if card.shapeless {
        let label = crate::i18n::tr("ui.lookup.shapeless");
        out.text(
            right,
            place.rect.y + 8.0,
            label,
            TEXT_SIZE - 1.0,
            TEXT_DIM,
            Align::Right,
        );
    }
    if let Some(ok) = card.craftable {
        let (key, color) = if ok {
            ("ui.recipe.avail.ok", GOOD)
        } else {
            ("ui.recipe.avail.missing", WARN)
        };
        let y = if card.process.is_some() {
            place.rect.y + 8.0
        } else {
            place.arrow.y - 18.0
        };
        let x = place.arrow.x + place.arrow.w / 2.0;
        let x = if card.process.is_some() { right } else { x };
        let align = if card.process.is_some() {
            Align::Right
        } else {
            Align::Center
        };
        out.text(x, y, crate::i18n::tr(key), TEXT_SIZE - 2.0, color, align);
    }
    if let Some((time_ms, energy)) = card.process {
        let sec = format!("{:.1}", time_ms as f32 / 1000.0);
        let line = crate::i18n::tr_args(
            "ui.recipe.process",
            &[
                ("sec", &sec),
                ("energy", &energy.to_string()),
                ("power", &crate::recipe_card::power(energy, time_ms)),
            ],
        );
        let y = place.rect.bottom() - 20.0;
        out.text(
            place.rect.x + 8.0,
            y,
            line,
            TEXT_SIZE - 1.0,
            TEXT_DIM,
            Align::Left,
        );
    }
}

fn plus(out: &mut DrawList, r: Rect, state: FillState, pointer: (f32, f32)) {
    let ready = state == FillState::Ready;
    win_button(out, r, r.contains(pointer.0, pointer.1), ready);
    let color = out.look.text(if ready { GOOD } else { TEXT_DIM });
    let c = r.inset(2.0 * ART + 1.0);
    out.fill(Rect::new(c.x, c.y + c.h / 2.0 - ART / 2.0, c.w, ART), color);
    out.fill(Rect::new(c.x + c.w / 2.0 - ART / 2.0, c.y, ART, c.h), color);
}

/// 画整个窗口。`fill` 按卡片给出“摆进合成格”的状态，没有按钮的卡片为 `None`。
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw(
    out: &mut DrawList,
    reg: &ItemRegistry,
    area: Rect,
    page: &Page,
    tier: Option<u8>,
    fill: &[Option<FillState>],
    pointer: (f32, f32),
) {
    let l = layout(area, page);
    tabs(out, reg, &l, page, pointer);
    surface(out, l.body);
    let fg = out.look.text(TEXT);
    for (b, right) in [(l.back, false), (l.close, true)] {
        win_button(out, b, b.contains(pointer.0, pointer.1), true);
        if right {
            out.text(
                b.x + b.w / 2.0,
                b.y + 3.0,
                "×",
                TITLE_SIZE,
                TEXT,
                Align::Center,
            );
        } else {
            arrow(out, b, false, fg);
        }
    }
    if page.categories.is_empty() {
        let at = l.body;
        out.text(
            at.x + at.w / 2.0,
            at.y + at.h / 2.0,
            crate::i18n::tr("ui.recipe.none"),
            TEXT_SIZE,
            TEXT,
            Align::Center,
        );
        return;
    }
    let flow_state = ButtonState {
        hover: l.flow.contains(pointer.0, pointer.1),
        ..ButtonState::default()
    };
    button_state(out, l.flow, &crate::i18n::tr("ui.flow.open"), flow_state);
    let mut title = station_name(reg, page.station());
    if let Some(t) = tier {
        title = crate::i18n::tr_args(
            "ui.lookup.station_tier",
            &[("station", &title), ("tier", &t.to_string())],
        );
    }
    step_row(out, l.title, &title, pointer);
    let number = format!("{}/{}", page.page + 1, page.pages);
    step_row(out, l.pager, &number, pointer);
    for (i, (place, card)) in l.cards.iter().zip(&page.cards).enumerate() {
        recipe_card(out, reg, place, card, pointer);
        if let Some(Some(state)) = fill.get(i) {
            plus(out, place.plus, *state, pointer);
        }
    }
}
