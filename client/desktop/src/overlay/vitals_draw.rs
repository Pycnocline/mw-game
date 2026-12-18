//! 生命条、氧气条和死亡画面。生命条在快捷栏左上方，氧气条在它右侧上方。

use super::{hud::label, Overlay};
use egui::{Align2, Color32, Painter, Pos2, Rect, Stroke, StrokeKind};
use mw_play::{HungerView, VitalsView};

/// 快捷栏的高度加下边距，条画在它上面。与 `mw_ui::hud::hotbar_rects` 同一套尺寸。
const ABOVE_HOTBAR: f32 = 36. + 10. + 8.;
/// 每颗心代表的生命点数。
const PER_HEART: u32 = 2;
const ICON: f32 = 16.;
const GAP: f32 = 2.;
/// 快捷栏九格的总宽。
const BAR_W: f32 = 9. * 36. + 8. * 3.;

fn hearts(p: &Painter, from: Pos2, v: &VitalsView) {
    let total = v.max_health.div_ceil(PER_HEART);
    for i in 0..total {
        let at = Pos2::new(from.x + i as f32 * (ICON + GAP), from.y);
        let r = Rect::from_min_size(at, egui::vec2(ICON, ICON));
        p.rect_stroke(
            r,
            3.,
            Stroke::new(1.5_f32, Color32::from_rgb(70, 10, 20)),
            StrokeKind::Inside,
        );
        let have = v.health.saturating_sub(i * PER_HEART).min(PER_HEART);
        let fill = Rect::from_min_size(
            r.min,
            egui::vec2(ICON * have as f32 / PER_HEART as f32, ICON),
        );
        let color = if v.burning {
            Color32::from_rgb(255, 140, 40)
        } else {
            Color32::from_rgb(220, 40, 55)
        };
        p.rect_filled(fill.shrink2(egui::vec2(0., 1.)), 3., color);
    }
}

/// 饱腹条画在快捷栏右上方，十格，每格两点，从右往左减少。
fn drumsticks(p: &Painter, right: f32, y: f32, h: &HungerView) {
    let total = u32::from(h.max).div_ceil(2);
    for i in 0..total {
        let at = Pos2::new(right - (i as f32 + 1.0) * (ICON + GAP), y);
        let r = Rect::from_min_size(at, egui::vec2(ICON, ICON));
        p.rect_stroke(
            r,
            ICON / 2.0,
            Stroke::new(1.5_f32, Color32::from_rgb(80, 45, 10)),
            StrokeKind::Inside,
        );
        let have = u32::from(h.bar).saturating_sub(i * 2).min(2);
        if have > 0 {
            let k = have as f32 / 2.0;
            p.circle_filled(
                r.center(),
                ICON / 2.0 * (0.4 + 0.5 * k),
                Color32::from_rgb(200, 130, 50),
            );
        }
    }
}

fn bubbles(p: &Painter, right: f32, y: f32, v: &VitalsView) {
    let total = 10u32;
    let per = (v.max_air_ms / total).max(1);
    for i in 0..total {
        let have = v.air_ms.saturating_sub(i * per).min(per);
        if have == 0 {
            continue;
        }
        let at = Pos2::new(right - (i as f32 + 0.5) * (ICON + GAP), y + ICON / 2.);
        let k = have as f32 / per as f32;
        p.circle_filled(
            at,
            ICON / 2. * (0.55 + 0.45 * k),
            Color32::from_rgba_unmultiplied(120, 190, 255, 220),
        );
        p.circle_stroke(
            at,
            ICON / 2.,
            Stroke::new(1.0_f32, Color32::from_rgb(40, 90, 160)),
        );
    }
}

impl Overlay {
    /// 生存模式下的生命条与氧气条；创造模式不画。
    pub(super) fn draw_vitals(
        &self,
        p: &Painter,
        screen: Rect,
        v: &VitalsView,
        hunger: Option<&HungerView>,
    ) {
        let left = screen.center().x - BAR_W / 2.;
        let y = screen.bottom() - ABOVE_HOTBAR - ICON;
        hearts(p, Pos2::new(left, y), v);
        let mut top = y;
        if let Some(h) = hunger.filter(|h| h.max > 0) {
            drumsticks(p, left + BAR_W, y, h);
            top = y - ICON - GAP;
        }
        if v.air_ms < v.max_air_ms {
            bubbles(p, left + BAR_W, top, v);
        }
    }

    /// 死亡画面：压暗、写死因和重生提示。
    pub(super) fn draw_death(&self, p: &Painter, screen: Rect) {
        p.rect_filled(
            screen,
            0.,
            Color32::from_rgba_unmultiplied(120, 10, 10, 150),
        );
        let c = screen.center();
        label(
            p,
            Pos2::new(c.x, c.y - 40.),
            Align2::CENTER_CENTER,
            "你死了",
            40.,
            Color32::WHITE,
        );
        let cause = self.death_cause.as_deref().unwrap_or("");
        label(
            p,
            Pos2::new(c.x, c.y + 10.),
            Align2::CENTER_CENTER,
            cause,
            18.,
            Color32::from_gray(230),
        );
        label(
            p,
            Pos2::new(c.x, c.y + 50.),
            Align2::CENTER_CENTER,
            "按 Enter 或空格重生",
            16.,
            Color32::from_rgb(255, 232, 160),
        );
    }
}
