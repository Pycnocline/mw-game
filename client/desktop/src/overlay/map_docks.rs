//! 全屏地图上的停靠点：画标记、认出鼠标指着的那个。
//!
//! 在视野外的停靠点钉在地图边上，不用先拖过去也能点。

use super::hud::HudInfo;
use super::map_draw::{full_rect, pos, PIXEL};
use super::Overlay;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke};
use mw_map::Viewport;
use mw_play::docks::DockPoint;
use mw_ui::i18n::tr;

/// 标记离地图边的最小距离。
const INSET: f32 = 10.;
/// 鼠标离标记多近算指着它，点。
const REACH: f32 = 12.;

fn mark(feet: (f32, f32), view: &Viewport, rect: Rect) -> Pos2 {
    let p = pos(feet.0, feet.1, view, rect.min, PIXEL);
    let inner = rect.shrink(INSET);
    Pos2::new(
        p.x.clamp(inner.left(), inner.right()),
        p.y.clamp(inner.top(), inner.bottom()),
    )
}

impl Overlay {
    /// 画停靠点。生存身份去不了的画成灰色。
    pub(super) fn draw_docks(&self, p: &Painter, view: &Viewport, rect: Rect, info: &HudInfo) {
        let hover = self.map.hover.map(|(x, y)| Pos2::new(x, y));
        for dock in &self.docks {
            let c = mark((dock.feet.x, dock.feet.z), view, rect);
            let open = info.creative || dock.powered;
            let color = if open {
                Color32::from_rgb(140, 235, 150)
            } else {
                Color32::from_gray(140)
            };
            p.circle_stroke(c, 6., Stroke::new(2_f32, color));
            p.circle_filled(c, 2., color);
            let mut label = tr(dock.name_key);
            if hover.is_some_and(|h| h.distance(c) <= REACH) {
                let key = if open {
                    "desk.map.dock_go"
                } else {
                    "desk.map.dock_unpowered"
                };
                label = format!("{label} · {}", tr(key));
            }
            // 靠右边的标记把字写在左侧，免得出界。
            let (anchor, dx) = if c.x > rect.center().x {
                (Align2::RIGHT_CENTER, -10.)
            } else {
                (Align2::LEFT_CENTER, 10.)
            };
            let at = c + egui::vec2(dx, 0.);
            p.text(at, anchor, label, FontId::proportional(14.), color);
        }
    }

    /// 鼠标指着的停靠点。`screen` 是屏幕大小（点），`here` 是玩家位置。
    pub fn dock_at_hover(&self, screen: (f32, f32), here: glam::Vec3) -> Option<DockPoint> {
        let (mx, my) = self.map.hover?;
        let (x, y, w, h) = full_rect(screen);
        let rect = Rect::from_min_size(Pos2::new(x, y), egui::vec2(w, h));
        let center = (here.x + self.map.pan.0, here.z + self.map.pan.1);
        let size = ((w / PIXEL) as u32, (h / PIXEL) as u32);
        let view = Viewport::new(center, self.map.scale, size);
        let gap =
            |d: &DockPoint| mark((d.feet.x, d.feet.z), &view, rect).distance(Pos2::new(mx, my));
        self.docks
            .iter()
            .filter(|d| gap(d) <= REACH)
            .min_by(|a, b| gap(a).total_cmp(&gap(b)))
            .cloned()
    }
}
