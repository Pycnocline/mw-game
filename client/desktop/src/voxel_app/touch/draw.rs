//! 屏幕上的摇杆和按钮。图案自绘，不用文字。

use super::{Button, Role, Touch, BUTTONS, RADIUS, STICK};
use egui::{pos2, Color32, Pos2, Shape, Stroke};
use glam::Vec2;

fn p(v: Vec2) -> Pos2 {
    pos2(v.x, v.y)
}

impl Touch {
    /// 没用过触屏时什么也不画。
    pub(in crate::voxel_app) fn draw(&self, ctx: &egui::Context) {
        if !self.seen {
            return;
        }
        let rect = ctx.content_rect();
        let size = Vec2::new(rect.width(), rect.height());
        let layer = egui::LayerId::new(egui::Order::Middle, egui::Id::new("touch"));
        let painter = ctx.layer_painter(layer);
        let line = Stroke::new(2., Color32::from_white_alpha(150));
        for b in BUTTONS {
            let on = match b {
                Button::Sneak => self.sneak,
                _ => self.fingers.iter().any(|f| f.role == Role::Button(b)),
            };
            let fill = Color32::from_black_alpha(if on { 150 } else { 70 });
            let at = b.at(size);
            painter.circle(p(at), RADIUS, fill, line);
            painter.extend(glyph(b, at, line));
        }
        if let Some(f) = self.fingers.iter().find(|f| f.role == Role::Stick) {
            painter.circle(p(f.start), STICK, Color32::from_black_alpha(50), line);
            let knob = f.start + (f.now - f.start).clamp_length_max(STICK);
            painter.circle_filled(p(knob), RADIUS * 0.7, Color32::from_white_alpha(120));
        }
    }
}

fn glyph(b: Button, at: Vec2, line: Stroke) -> Vec<Shape> {
    let path = |points: &[[f32; 2]]| {
        let points = points.iter().map(|q| p(at + Vec2::from(*q))).collect();
        Shape::line(points, line)
    };
    match b {
        Button::Jump => vec![path(&[[-9., 5.], [0., -6.], [9., 5.]])],
        Button::Sneak => vec![path(&[[-9., -5.], [0., 6.], [9., -5.]])],
        Button::Bag => vec![
            path(&[[-9., -4.], [-9., 9.], [9., 9.], [9., -4.], [-9., -4.]]),
            path(&[[-5., -4.], [-5., -10.], [5., -10.], [5., -4.]]),
        ],
        Button::Pause => vec![path(&[[-4., -8.], [-4., 8.]]), path(&[[4., -8.], [4., 8.]])],
    }
}
