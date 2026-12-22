use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Painter, Rect, Stroke, StrokeKind};
use mw_ui::draw::{Align, Color, DrawCmd, DrawList, Rect as UiRect};

use crate::icons::IconSource;

fn color(c: Color) -> Color32 {
    Color32::from_rgba_unmultiplied(c.0, c.1, c.2, c.3)
}

/// 界面坐标乘 `scale` 再平移 `origin`，得到 egui 点坐标。`scale` 即玩家设置的界面缩放。
struct Map {
    scale: f32,
    origin: egui::Vec2,
}

impl Map {
    fn rect(&self, r: &UiRect) -> Rect {
        let min = pos2(r.x, r.y) * self.scale + self.origin;
        Rect::from_min_size(min, vec2(r.w, r.h) * self.scale)
    }
}

pub fn paint(
    painter: &Painter,
    list: &DrawList,
    scale: f32,
    origin: egui::Vec2,
    icons: &dyn IconSource,
) {
    let map = Map { scale, origin };
    for cmd in &list.cmds {
        match cmd {
            DrawCmd::Fill { rect, color: c } => {
                painter.rect_filled(map.rect(rect), CornerRadius::ZERO, color(*c));
            }
            DrawCmd::Frame {
                rect,
                color: c,
                width,
            } => {
                let stroke = Stroke::new(width * scale, color(*c));
                painter.rect_stroke(
                    map.rect(rect),
                    CornerRadius::ZERO,
                    stroke,
                    StrokeKind::Inside,
                );
            }
            DrawCmd::Text {
                x,
                y,
                text,
                size,
                color: c,
                align,
            } => {
                let at = pos2(*x, *y) * scale + origin;
                let anchor = match align {
                    Align::Left => Align2::LEFT_TOP,
                    Align::Center => Align2::CENTER_TOP,
                    Align::Right => Align2::RIGHT_TOP,
                };
                // 界面按字号给行高排版；字体实际行高更大，居中到字号框里才不偏下。
                let font = FontId::proportional(size * scale);
                let row = painter.fonts_mut(|f| f.row_height(&font));
                let at = at - vec2(0.0, (row - size * scale) / 2.0);
                painter.text(at, anchor, text, font, color(*c));
            }
            DrawCmd::Item {
                rect,
                item,
                color: c,
            } => icons.paint(painter, map.rect(rect), *item, color(*c)),
        }
    }
}
