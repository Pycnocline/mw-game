//! 配方卡片：制作地点、材料、成品，以及加工配方的耗时和能量。

use mw_items::lookup::Availability;
use mw_items::{ItemRegistry, Kind, Recipe};

use crate::draw::{Align, DrawList, Rect};
use crate::theme::*;
use crate::widgets::slot;

/// 在 (x, y) 处绘制，成品格靠 `right` 对齐。
pub fn draw(
    out: &mut DrawList,
    reg: &ItemRegistry,
    r: &Recipe,
    avail: &Availability,
    x: f32,
    y: f32,
    right: f32,
) {
    let station = reg.id(&r.station).map_or(
        match r.station.as_str() {
            "hand" => "随身合成".to_string(),
            "workbench" => "工作台".to_string(),
            other => other.to_string(),
        },
        |id| reg.get(id).name.clone(),
    );
    out.text(x, y, station, TEXT_SIZE, ACCENT, Align::Left);
    let (label, color) = if avail.craftable {
        ("材料齐全", GOOD)
    } else {
        ("缺少材料", WARN)
    };
    out.text(right, y, label, TEXT_SIZE, color, Align::Right);
    let step = SLOT_SIZE + SLOT_GAP;
    for (i, need) in r.ingredients().iter().enumerate() {
        let rect = Rect::new(
            x + (i % 4) as f32 * step,
            y + 20.0 + (i / 4) as f32 * step,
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
        let line = format!("耗时 {:.1} 秒　能量 {}", *time_ms as f32 / 1000.0, energy);
        out.text(
            x,
            y + 20.0 + 2.0 * step + 4.0,
            line,
            TEXT_SIZE,
            TEXT_DIM,
            Align::Left,
        );
    }
}
