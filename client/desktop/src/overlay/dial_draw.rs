//! 准星下方的飞行速度条。

use super::dial::{speed_at, spot_of, MARKS};
use super::Overlay;
use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Rect};
use mw_ui::i18n::{tr, tr_args};

const WIDTH: f32 = 420.0;

impl Overlay {
    pub(super) fn draw_speed_dial(&self, p: &Painter) {
        let Some(spot) = self.speed_dial else { return };
        let screen = p.clip_rect();
        let mid = pos2(screen.center().x, screen.center().y + 90.0);
        let width = WIDTH.min(screen.width() - 32.0);
        let left = mid.x - width * 0.5;
        let back = Rect::from_center_size(mid, vec2(width + 32.0, 108.0));
        p.rect_filled(back, 8.0, Color32::from_black_alpha(170));
        let text = |x: f32, y: f32, s: &str, size: f32, color: Color32| {
            let font = FontId::proportional(size);
            p.text(pos2(x, y), Align2::CENTER_CENTER, s, font, color);
        };
        let speed = speed_at(spot);
        let title = if speed <= 0.0 {
            tr("desk.hud.dial_auto")
        } else {
            tr_args("desk.hud.dial_speed", &[("speed", &format!("{speed:.0}"))])
        };
        text(mid.x, mid.y - 32.0, &title, 20.0, Color32::WHITE);
        let bar = Rect::from_min_size(pos2(left, mid.y - 3.0), vec2(width, 6.0));
        p.rect_filled(bar, 3.0, Color32::from_gray(90));
        let blue = Color32::from_rgb(150, 220, 255);
        let at = |t: f32| left + width * t;
        for mark in [0.0].into_iter().chain(MARKS) {
            let x = at(spot_of(mark));
            let label = if mark > 0.0 {
                format!("{mark:.0}")
            } else {
                tr("desk.hud.dial_auto_mark")
            };
            p.circle_filled(pos2(x, mid.y), 3.0, Color32::from_gray(200));
            text(x, mid.y + 15.0, &label, 12.0, Color32::from_gray(200));
        }
        // 吸附时滑块停在刻度上。
        let knob = if speed > 0.0 && MARKS.contains(&speed) {
            spot_of(speed)
        } else {
            spot
        };
        p.circle_filled(pos2(at(knob), mid.y), 9.0, blue);
        let hint = tr("desk.hud.dial_hint");
        text(mid.x, mid.y + 36.0, &hint, 12.0, Color32::from_gray(170));
    }
}
