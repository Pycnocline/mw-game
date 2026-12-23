//! 生命条、饱腹条、氧气条和死亡画面。生命条贴快捷栏左端、饱腹条贴右端，都在快捷栏正上方；
//! 氧气条在饱腹条上一行。尺寸跟界面缩放一起走，位置由快捷栏的实际矩形决定。

use super::vitals_icons::{self, art_size, Fill, Tones, BUBBLE, CELLS, DRUMSTICK, HEART};
use super::{hud::label, Overlay};
use egui::{Align2, Color32, Painter, Pos2, Rect};
use mw_play::{HungerView, VitalsView};
use mw_ui::i18n::tr;

/// 图标行底边到快捷栏上沿的距离，界面单位。中间留给经验槽。
const LIFT: f32 = mw_ui::hud::XP_LIFT + 2. * mw_ui::hud::ART;
/// 每颗心、每格饱腹代表的点数。
const PER_ICON: u32 = 2;
/// 相邻图标的起点间隔，美术像素：比图标窄一格，描边叠在一起。
const PITCH: f32 = (CELLS - 1) as f32;

const HEART_TONES: Tones = [
    Color32::from_rgb(214, 36, 54),
    Color32::from_rgb(255, 150, 150),
    Color32::from_rgb(146, 16, 42),
];
const BURNING_TONES: Tones = [
    Color32::from_rgb(255, 140, 40),
    Color32::from_rgb(255, 224, 130),
    Color32::from_rgb(196, 80, 16),
];
const FOOD_TONES: Tones = [
    Color32::from_rgb(178, 104, 44),
    Color32::from_rgb(232, 170, 96),
    Color32::from_rgb(120, 62, 28),
];
const AIR_TONES: Tones = [
    Color32::from_rgb(104, 176, 244),
    Color32::from_rgb(232, 246, 255),
    Color32::from_rgb(52, 112, 196),
];

/// 饱腹图标轮廓是斜的，叠着画分不清有几个，一格挨一格摆。
const FOOD_PITCH: f32 = CELLS as f32;

/// 一行 `n` 个图标的宽度。
fn row_width(n: u32, art: f32, pitch: f32) -> f32 {
    if n == 0 {
        0.
    } else {
        ((n - 1) as f32 * pitch + CELLS as f32) * art
    }
}

fn fill_of(have: u32, half: Fill) -> Fill {
    match have {
        0 => Fill::Empty,
        1 => half,
        _ => Fill::Full,
    }
}

fn hearts(p: &Painter, from: Pos2, art: f32, v: &VitalsView) {
    let tones = if v.burning {
        BURNING_TONES
    } else {
        HEART_TONES
    };
    for i in 0..v.max_health.div_ceil(PER_ICON) {
        let at = Pos2::new(from.x + i as f32 * PITCH * art, from.y);
        let have = v.health.saturating_sub(i * PER_ICON).min(PER_ICON);
        let fill = fill_of(have, Fill::Left);
        vitals_icons::draw(p, at, art, &HEART, fill, tones);
    }
}

/// 饱腹条画在快捷栏右上方，从右往左数，减少时左边的先空。
fn drumsticks(p: &Painter, right: f32, y: f32, art: f32, h: &HungerView) {
    // 从左往右画，和生命行一样让右边的描边压住左边。
    for i in (0..u32::from(h.max).div_ceil(PER_ICON)).rev() {
        let at = Pos2::new(right - (i as f32 * FOOD_PITCH + CELLS as f32) * art, y);
        let have = u32::from(h.bar).saturating_sub(i * PER_ICON).min(PER_ICON);
        let fill = fill_of(have, Fill::Right);
        vitals_icons::draw(p, at, art, &DRUMSTICK, fill, FOOD_TONES);
    }
}

fn bubbles(p: &Painter, right: f32, y: f32, art: f32, v: &VitalsView) {
    let total = 10u32;
    let per = (v.max_air_ms / total).max(1);
    for i in (0..total).rev() {
        if v.air_ms.saturating_sub(i * per) == 0 {
            continue;
        }
        let at = Pos2::new(right - (i as f32 * PITCH + CELLS as f32) * art, y);
        vitals_icons::draw(p, at, art, &BUBBLE, Fill::Full, AIR_TONES);
    }
}

/// 各条占的矩形，布局与绘制分开，方便测试。
pub(super) struct VitalsRects {
    pub hearts: Rect,
    pub hunger: Option<Rect>,
    pub air: Option<Rect>,
}

/// 生命条贴快捷栏左端，饱腹条贴右端，都在经验槽上方；氧气条在饱腹条上一行
/// （没有饱腹条时在原位）。`scale` 是界面缩放，`art` 是一个美术像素的边长（点）。
pub(super) fn vitals_rects(
    hotbar: Rect,
    scale: f32,
    art: f32,
    v: &VitalsView,
    hunger: Option<&HungerView>,
) -> VitalsRects {
    let icon = CELLS as f32 * art;
    let y = hotbar.top() - LIFT * scale - icon;
    let hearts = Rect::from_min_size(
        Pos2::new(hotbar.left(), y),
        egui::vec2(row_width(v.max_health.div_ceil(PER_ICON), art, PITCH), icon),
    );
    let right_row = |n: u32, y: f32, pitch: f32| {
        let w = row_width(n, art, pitch);
        Rect::from_min_size(Pos2::new(hotbar.right() - w, y), egui::vec2(w, icon))
    };
    let hunger_rect = hunger
        .filter(|h| h.max > 0)
        .map(|h| right_row(u32::from(h.max).div_ceil(PER_ICON), y, FOOD_PITCH));
    let air_y = if hunger_rect.is_some() {
        y - icon - art
    } else {
        y
    };
    let air = (v.air_ms < v.max_air_ms).then(|| right_row(10, air_y, PITCH));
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
        let art = art_size(mw_ui::hud::ART * scale, p.ctx().pixels_per_point());
        let r = vitals_rects(hotbar, scale, art, v, hunger);
        hearts(p, r.hearts.min, art, v);
        if let (Some(h), Some(rect)) = (hunger.filter(|h| h.max > 0), r.hunger) {
            drumsticks(p, rect.right(), rect.top(), art, h);
        }
        if let Some(rect) = r.air {
            bubbles(p, rect.right(), rect.top(), art, v);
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
            saturation: 5_000,
            shaking: false,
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
                let r = vitals_rects(bar, scale, 2. * scale, &vitals(), Some(&hunger()));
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
        let r = vitals_rects(bar, 2., 4., &vitals(), None);
        assert!(r.hunger.is_none());
        assert_eq!(r.air.unwrap().top(), r.hearts.top());
    }

    #[test]
    fn air_bar_is_hidden_while_the_lungs_are_full() {
        let mut v = vitals();
        v.air_ms = v.max_air_ms;
        let bar = hotbar((1280., 720.), 1.);
        assert!(vitals_rects(bar, 1., 2., &v, Some(&hunger())).air.is_none());
    }
}
