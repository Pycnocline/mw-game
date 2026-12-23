//! 平视显示的层叠与避让：把 `mw-hudlayout` 接到 egui 的矩形和文字上。
//!
//! 固定位置的元素（快捷栏、生命条）先登记，状态行和提示后请求位置，
//! 这样窗口再窄、元素再多，文字也不会被快捷栏盖住。

use super::hud::HudInfo;
use super::vitals_draw::vitals_rects;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect};
use mw_hudlayout::{Layer, Rect as LRect, Shift, Stage};

pub(super) fn to_layout(r: Rect) -> LRect {
    LRect::new(r.min.x, r.min.y, r.width(), r.height())
}

pub(super) fn from_layout(r: LRect) -> Rect {
    Rect::from_min_size(Pos2::new(r.x, r.y), egui::vec2(r.w, r.h))
}

/// 本帧已经占住位置的常驻元素：快捷栏，以及生存模式的各条。
pub(super) fn hud_stage(screen: Rect, hotbar: Rect, info: &HudInfo) -> Stage {
    let mut stage = Stage::new(to_layout(screen), 4.);
    stage.reserve("hotbar", Layer::Hud, to_layout(hotbar));
    if let Some(v) = info.vitals.as_ref().filter(|v| !v.dead) {
        let scale = info.gui_scale.max(0.5);
        // 按名义尺寸预留：实际图标对齐到整像素后只会更小。
        let art = mw_ui::hud::ART * scale;
        let r = vitals_rects(hotbar, scale, art, v, info.hunger.as_ref());
        stage.reserve("hearts", Layer::Hud, to_layout(r.hearts));
        for (id, rect) in [("armor", r.armor), ("hunger", r.hunger), ("air", r.air)] {
            if let Some(rect) = rect {
                stage.reserve(id, Layer::Hud, to_layout(rect));
            }
        }
    }
    stage
}

/// 给一块文字找不被快捷栏和各条盖住的位置，往上挪。
pub(super) fn place_up(stage: &mut Stage, id: &'static str, layer: Layer, want: Rect) -> Rect {
    from_layout(stage.place(id, layer, to_layout(want), Shift::Up))
}

/// 量出文字（含底板）的大小，请求一个不被快捷栏等盖住的位置，往上挪。返回新的锚点位置。
#[allow(clippy::too_many_arguments)]
pub(super) fn placed(
    p: &Painter,
    stage: &mut Stage,
    id: &'static str,
    layer: Layer,
    at: Pos2,
    anchor: Align2,
    text: &str,
    size: f32,
) -> (Pos2, Align2) {
    placed_dir(p, stage, (id, layer, Shift::Up), (at, anchor), text, size)
}

/// 同 [`placed`]，可指定往哪边挪。`who` 是（登记名、层级、避让方向）。
pub(super) fn placed_dir(
    p: &Painter,
    stage: &mut Stage,
    who: (&'static str, Layer, Shift),
    place: (Pos2, Align2),
    text: &str,
    size: f32,
) -> (Pos2, Align2) {
    let (id, layer, dir) = who;
    let size = p
        .layout_no_wrap(text.to_string(), FontId::proportional(size), Color32::WHITE)
        .size();
    let want = place
        .1
        .anchor_size(place.0, size)
        .expand2(egui::vec2(5., 2.));
    let r = from_layout(stage.place(id, layer, to_layout(want), dir)).shrink2(egui::vec2(5., 2.));
    (r.min, Align2::LEFT_TOP)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_text_dodges_a_wide_hotbar() {
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(400., 300.));
        let hotbar = Rect::from_min_size(Pos2::new(20., 250.), egui::vec2(360., 40.));
        let mut stage = Stage::new(to_layout(screen), 4.);
        stage.reserve("hotbar", Layer::Hud, to_layout(hotbar));
        let want = Rect::from_min_size(Pos2::new(12., 270.), egui::vec2(100., 18.));
        let got = place_up(&mut stage, "status", Layer::Info, want);
        assert!(!got.intersects(hotbar));
        assert_eq!(got.min.x, 12.);
    }
}
