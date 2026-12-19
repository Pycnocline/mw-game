//! 生命条、饱腹条、氧气条和死亡画面。生命条贴快捷栏左端、饱腹条贴右端，都在快捷栏正上方；
//! 氧气条在饱腹条上一行。尺寸跟界面缩放一起走，位置由快捷栏的实际矩形决定。

use super::{hud::label, Overlay};
use egui::{Align2, Color32, Painter, Pos2, Rect, Stroke, StrokeKind};
use mw_play::{HungerView, VitalsView};
use mw_ui::i18n::tr;

/// 条与快捷栏上沿的间隔，界面点数。
const LIFT: f32 = 4.;
/// 每颗心代表的生命点数。
const PER_HEART: u32 = 2;
const ICON: f32 = 14.;
const GAP: f32 = 2.;

fn hearts(p: &Painter, from: Pos2, k: f32, v: &VitalsView) {
    let (icon, gap) = (ICON * k, GAP * k);
    let total = v.max_health.div_ceil(PER_HEART);
    for i in 0..total {
        let at = Pos2::new(from.x + i as f32 * (icon + gap), from.y);
        let r = Rect::from_min_size(at, egui::vec2(icon, icon));
        p.rect_stroke(
            r,
            3.,
            Stroke::new(1.5_f32, Color32::from_rgb(70, 10, 20)),
            StrokeKind::Inside,
        );
        let have = v.health.saturating_sub(i * PER_HEART).min(PER_HEART);
        let fill = Rect::from_min_size(
            r.min,
            egui::vec2(icon * have as f32 / PER_HEART as f32, icon),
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
fn drumsticks(p: &Painter, right: f32, y: f32, k: f32, h: &HungerView) {
    let (icon, gap) = (ICON * k, GAP * k);
    let total = u32::from(h.max).div_ceil(2);
    for i in 0..total {
        let at = Pos2::new(right - (i as f32 + 1.0) * (icon + gap), y);
        let r = Rect::from_min_size(at, egui::vec2(icon, icon));
        p.rect_stroke(
            r,
            icon / 2.0,
            Stroke::new(1.5_f32, Color32::from_rgb(80, 45, 10)),
            StrokeKind::Inside,
        );
        let have = u32::from(h.bar).saturating_sub(i * 2).min(2);
        if have > 0 {
            p.circle_filled(
                r.center(),
                icon / 2.0 * (0.4 + 0.5 * have as f32 / 2.0),
                Color32::from_rgb(200, 130, 50),
            );
        }
    }
}

fn bubbles(p: &Painter, right: f32, y: f32, k: f32, v: &VitalsView) {
    let (icon, gap) = (ICON * k, GAP * k);
    let total = 10u32;
    let per = (v.max_air_ms / total).max(1);
    for i in 0..total {
        let have = v.air_ms.saturating_sub(i * per).min(per);
        if have == 0 {
            continue;
        }
        let at = Pos2::new(right - (i as f32 + 0.5) * (icon + gap), y + icon / 2.);
        let fill = have as f32 / per as f32;
        p.circle_filled(
            at,
            icon / 2. * (0.55 + 0.45 * fill),
            Color32::from_rgba_unmultiplied(120, 190, 255, 220),
        );
        p.circle_stroke(
            at,
            icon / 2.,
            Stroke::new(1.0_f32, Color32::from_rgb(40, 90, 160)),
        );
    }
}

/// 各条占的矩形，布局与绘制分开，方便测试。
pub(super) struct VitalsRects {
    pub hearts: Rect,
    pub hunger: Option<Rect>,
    pub air: Option<Rect>,
}

/// 生命条贴快捷栏左端，饱腹条贴右端，都在快捷栏正上方；氧气条在饱腹条上一行
/// （没有饱腹条时在原位）。
pub(super) fn vitals_rects(
    hotbar: Rect,
    scale: f32,
    v: &VitalsView,
    hunger: Option<&HungerView>,
) -> VitalsRects {
    let (icon, gap) = (ICON * scale, GAP * scale);
    let y = hotbar.top() - LIFT * scale - icon;
    let row = |n: u32| (n as f32 * (icon + gap) - gap).max(0.);
    let hearts = Rect::from_min_size(
        Pos2::new(hotbar.left(), y),
        egui::vec2(row(v.max_health.div_ceil(PER_HEART)), icon),
    );
    let hunger_rect = hunger.filter(|h| h.max > 0).map(|h| {
        let w = row(u32::from(h.max).div_ceil(2));
        Rect::from_min_size(Pos2::new(hotbar.right() - w, y), egui::vec2(w, icon))
    });
    let air_y = if hunger_rect.is_some() {
        y - icon - gap
    } else {
        y
    };
    let air = (v.air_ms < v.max_air_ms).then(|| {
        let w = row(10);
        Rect::from_min_size(Pos2::new(hotbar.right() - w, air_y), egui::vec2(w, icon))
    });
    VitalsRects {
        hearts,
        hunger: hunger_rect,
        air,
    }
}

impl Overlay {
    /// 生存模式下的生命条、饱腹条与氧气条；创造模式不画。
    /// `hotbar` 是快捷栏在屏幕上的实际矩形，`scale` 是界面缩放。
    pub(super) fn draw_vitals(
        &self,
        p: &Painter,
        hotbar: Rect,
        scale: f32,
        v: &VitalsView,
        hunger: Option<&HungerView>,
    ) {
        let r = vitals_rects(hotbar, scale, v, hunger);
        hearts(p, r.hearts.min, scale, v);
        if let (Some(h), Some(rect)) = (hunger.filter(|h| h.max > 0), r.hunger) {
            drumsticks(p, rect.right(), rect.top(), scale, h);
        }
        if let Some(rect) = r.air {
            bubbles(p, rect.right(), rect.top(), scale, v);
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
            &tr("desk.vitals.dead"),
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
            &tr("desk.vitals.respawn"),
            16.,
            Color32::from_rgb(255, 232, 160),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_play::Intensity;

    fn vitals() -> VitalsView {
        VitalsView {
            health: 20,
            max_health: 20,
            air_ms: 3000,
            max_air_ms: 10000,
            burning: false,
            dead: false,
        }
    }

    fn hunger() -> HungerView {
        HungerView {
            bar: 20,
            max: 20,
            eating: 0.,
            intensity: Intensity::Standard,
        }
    }

    /// 与桌面真实用的快捷栏同一套算法：`hud::hotbar_rects` 乘界面缩放。
    fn hotbar(window: (f32, f32), scale: f32) -> Rect {
        let rects = mw_ui::hud::hotbar_rects((window.0 / scale, window.1 / scale));
        let (a, b) = (rects[0], rects[rects.len() - 1]);
        Rect::from_min_max(
            Pos2::new(a.x * scale, a.y * scale),
            Pos2::new((b.x + b.w) * scale, (a.y + a.h) * scale),
        )
    }

    #[test]
    fn bars_sit_above_the_hotbar_at_every_scale_and_window_size() {
        for window in [(1042., 516.), (1280., 720.), (1920., 1080.), (800., 600.)] {
            for scale in [1., 1.5, 2., 3.] {
                let bar = hotbar(window, scale);
                let r = vitals_rects(bar, scale, &vitals(), Some(&hunger()));
                let all = [Some(r.hearts), r.hunger, r.air];
                for rect in all.into_iter().flatten() {
                    assert!(
                        rect.bottom() <= bar.top(),
                        "{window:?} x{scale}: {rect:?} 压到快捷栏 {bar:?}"
                    );
                    assert!(rect.left() >= bar.left() - 0.5 && rect.right() <= bar.right() + 0.5);
                }
                // 生命在左、饱腹在右，互不重叠；氧气在饱腹正上方一行。
                let (h, f, a) = (r.hearts, r.hunger.unwrap(), r.air.unwrap());
                assert!((h.left() - bar.left()).abs() < 0.5);
                assert!((f.right() - bar.right()).abs() < 0.5);
                assert!(h.right() <= f.left(), "{window:?} x{scale}");
                assert!(a.bottom() <= f.top() && (a.right() - f.right()).abs() < 0.5);
            }
        }
    }

    #[test]
    fn without_hunger_the_air_bar_takes_the_hunger_row() {
        let bar = hotbar((1280., 720.), 2.);
        let r = vitals_rects(bar, 2., &vitals(), None);
        assert!(r.hunger.is_none());
        assert_eq!(r.air.unwrap().top(), r.hearts.top());
    }

    #[test]
    fn air_bar_is_hidden_while_the_lungs_are_full() {
        let mut v = vitals();
        v.air_ms = v.max_air_ms;
        let bar = hotbar((1280., 720.), 1.);
        assert!(vitals_rects(bar, 1., &v, Some(&hunger())).air.is_none());
    }
}
