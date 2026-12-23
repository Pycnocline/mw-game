//! 生命条、饱腹条、氧气条和死亡画面。生命条贴快捷栏左端、饱腹条贴右端，都在快捷栏正上方；
//! 氧气条在饱腹条上一行。尺寸跟界面缩放一起走，位置由快捷栏的实际矩形决定。

use super::vitals_icons::{self, art_size, Fill, Tones, ARMOR, BUBBLE, CELLS, DRUMSTICK, HEART};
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
const ARMOR_TONES: Tones = [
    Color32::from_rgb(168, 180, 196),
    Color32::from_rgb(234, 240, 248),
    Color32::from_rgb(98, 110, 126),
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

/// 计算饱腹条图标的竖直抖动偏移（像素）。
/// 饱食度 `<= 6` 时持续轻抖；更高但 `shaking == true`（饱和耗尽且在消耗）时每隔约 3 秒短促抖动一次。
pub(super) fn shake_offset(time: f64, idx: u32, art: f32, bar: u8) -> f32 {
    let active = if bar <= 6 {
        true
    } else {
        (time.rem_euclid(3.0)) < 0.6
    };
    if !active {
        return 0.0;
    }
    let phase = (time * 18.0).floor() as u32;
    let hash = phase.wrapping_mul(31).wrapping_add(idx.wrapping_mul(17));
    match hash % 3 {
        0 => -art * 0.75,
        1 => art * 0.75,
        _ => 0.0,
    }
}

/// 饱腹条画在快捷栏右上方，从右往左数，减少时左边的先空。
fn drumsticks(p: &Painter, right: f32, y: f32, art: f32, time: f64, h: &HungerView) {
    // 从左往右画，和生命行一样让右边的描边压住左边。
    for i in (0..u32::from(h.max).div_ceil(PER_ICON)).rev() {
        let dy = if h.shaking {
            shake_offset(time, i, art, h.bar)
        } else {
            0.0
        };
        let at = Pos2::new(right - (i as f32 * FOOD_PITCH + CELLS as f32) * art, y + dy);
        let have = u32::from(h.bar).saturating_sub(i * PER_ICON).min(PER_ICON);
        let fill = fill_of(have, Fill::Right);
        vitals_icons::draw(p, at, art, &DRUMSTICK, fill, FOOD_TONES);
    }
}

/// 在饱腹条上方绘制细长的进食进度条。
fn draw_eating_bar(p: &Painter, rect: Rect, fraction: f32) {
    let f = fraction.clamp(0.0, 1.0);
    let bg = mw_ui::theme::PANEL;
    let bar = mw_ui::theme::ACCENT;
    let edge = mw_ui::theme::PANEL_EDGE;
    p.rect_filled(
        rect,
        0.0,
        Color32::from_rgba_unmultiplied(bg.0, bg.1, bg.2, 210),
    );
    let fill = Rect::from_min_size(rect.min, egui::vec2(rect.width() * f, rect.height()));
    p.rect_filled(fill, 0.0, Color32::from_rgb(bar.0, bar.1, bar.2));
    p.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(1.0_f32, Color32::from_rgb(edge.0, edge.1, edge.2)),
        egui::StrokeKind::Inside,
    );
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

fn armor_bar(p: &Painter, from: Pos2, art: f32, v: &VitalsView) {
    for i in 0..10u32 {
        let at = Pos2::new(from.x + i as f32 * PITCH * art, from.y);
        let have = v.armor.min(20).saturating_sub(i * PER_ICON).min(PER_ICON);
        vitals_icons::draw(p, at, art, &ARMOR, fill_of(have, Fill::Left), ARMOR_TONES);
    }
}

/// 各条占的矩形，布局与绘制分开，方便测试。
pub(super) struct VitalsRects {
    pub hearts: Rect,
    pub armor: Option<Rect>,
    pub hunger: Option<Rect>,
    pub eating: Option<Rect>,
    pub air: Option<Rect>,
}

/// 生命条贴快捷栏左端，饱腹条贴右端，都在经验槽上方；进食条贴饱腹条上方；氧气条再往上。
/// `scale` 是界面缩放，`art` 是一个美术像素的边长（点）。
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
    let armor = (v.armor > 0).then(|| {
        Rect::from_min_size(
            Pos2::new(hotbar.left(), hearts.top() - icon - art),
            egui::vec2(row_width(10, art, PITCH), icon),
        )
    });
    let right_row = |n: u32, y: f32, pitch: f32| {
        let w = row_width(n, art, pitch);
        Rect::from_min_size(Pos2::new(hotbar.right() - w, y), egui::vec2(w, icon))
    };
    let hunger_rect = hunger
        .filter(|h| h.max > 0)
        .map(|h| right_row(u32::from(h.max).div_ceil(PER_ICON), y, FOOD_PITCH));
    let eating = hunger
        .filter(|h| h.max > 0 && h.eating > 0.0)
        .and(hunger_rect)
        .map(|hr| {
            let bar_h = (2.5 * art).max(4.0);
            Rect::from_min_size(
                Pos2::new(hr.left(), hr.top() - bar_h - art),
                egui::vec2(hr.width(), bar_h),
            )
        });
    let air_y = if let Some(er) = eating {
        er.top() - icon - art
    } else if hunger_rect.is_some() {
        y - icon - art
    } else {
        y
    };
    let air = (v.air_ms < v.max_air_ms).then(|| right_row(10, air_y, PITCH));
    VitalsRects {
        hearts,
        armor,
        hunger: hunger_rect,
        eating,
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
        let time = p.ctx().input(|i| i.time);
        let r = vitals_rects(hotbar, scale, art, v, hunger);
        hearts(p, r.hearts.min, art, v);
        if let Some(rect) = r.armor {
            armor_bar(p, rect.min, art, v);
        }
        if let (Some(h), Some(rect)) = (hunger.filter(|h| h.max > 0), r.hunger) {
            drumsticks(p, rect.right(), rect.top(), art, time, h);
        }
        if let (Some(h), Some(rect)) = (hunger, r.eating) {
            draw_eating_bar(p, rect, h.eating);
        }
        if let Some(rect) = r.air {
            bubbles(p, rect.right(), rect.top(), art, v);
        }
    }

    /// 镜头浸在熔岩里时的橙红遮罩与深色热浪边框。
    pub(super) fn draw_lava_veil(&self, p: &Painter, screen: Rect) {
        p.rect_filled(
            screen,
            0.,
            Color32::from_rgba_unmultiplied(208, 56, 12, 218),
        );
        p.rect_stroke(
            screen,
            0.,
            egui::Stroke::new(24.0_f32, Color32::from_rgba_unmultiplied(120, 18, 4, 150)),
            egui::StrokeKind::Inside,
        );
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
