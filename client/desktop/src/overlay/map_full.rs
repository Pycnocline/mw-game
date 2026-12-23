//! 全屏地图：盖住画面的大地图，以及指针位置换算和右键加路标。

use super::hud::HudInfo;
use super::map_draw::{arrow, full_rect, marker, pos, upload, PIXEL};
use super::Overlay;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind};
use mw_map::{render, Viewport};
use mw_ui::i18n::{tr, tr_args};

impl Overlay {
    /// 全屏地图，盖住画面。
    pub(super) fn draw_full_map(&self, ctx: &egui::Context, p: &Painter, info: &HudInfo) {
        let screen = ctx.content_rect();
        p.rect_filled(screen, 0., Color32::from_black_alpha(170));
        let (x, y, w, h) = full_rect((screen.width(), screen.height()));
        let rect = Rect::from_min_size(Pos2::new(x, y), egui::vec2(w, h));
        let size = ((w / PIXEL) as u32, (h / PIXEL) as u32);
        let center = (
            info.pos.x as f32 + self.map.pan.0,
            info.pos.z as f32 + self.map.pan.1,
        );
        let view = Viewport::new(center, self.map.scale, size);
        {
            let mut g = self.gfx.borrow_mut();
            let key = (
                center.0.floor() as i32,
                center.1.floor() as i32,
                (self.map.scale * 100.) as i32,
                size.0,
                size.1,
            );
            if g.full.is_none() || g.full_dirty || g.full_key != key {
                upload(ctx, &mut g.full, "mw-map", &render(&self.cache, &view));
                (g.full_key, g.full_dirty) = (key, false);
            }
            if let Some(t) = &g.full {
                p.image(
                    t.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                    Color32::WHITE,
                );
            }
        }
        p.rect_stroke(
            rect.expand(2.),
            2.,
            Stroke::new(2_f32, Color32::from_gray(210)),
            StrokeKind::Outside,
        );
        if self.map.scale <= 4. {
            // 区块网格线：每 16 格一条。
            let (lo, hi) = (
                view.to_world(0., 0.),
                view.to_world(size.0 as f32, size.1 as f32),
            );
            let line = Stroke::new(1_f32, Color32::from_white_alpha(28));
            let first = |v: f32| (v / 16.).floor() as i32 + 1;
            let clip = p.with_clip_rect(rect);
            for k in first(lo.0)..=(hi.0 / 16.).floor() as i32 {
                let x = pos((k * 16) as f32, lo.1, &view, rect.min, PIXEL).x;
                clip.line_segment(
                    [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                    line,
                );
            }
            for k in first(lo.1)..=(hi.1 / 16.).floor() as i32 {
                let y = pos(lo.0, (k * 16) as f32, &view, rect.min, PIXEL).y;
                clip.line_segment(
                    [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                    line,
                );
            }
        }
        let font = FontId::proportional(14.);
        let clip = p.with_clip_rect(rect);
        for wp in self.waypoints.list() {
            let c = pos(
                wp.pos[0] as f32 + 0.5,
                wp.pos[2] as f32 + 0.5,
                &view,
                rect.min,
                PIXEL,
            );
            if rect.contains(c) {
                marker(&clip, c, Color32::from_rgb(255, 120, 90));
                clip.text(
                    c + egui::vec2(8., -2.),
                    Align2::LEFT_CENTER,
                    &wp.name,
                    font.clone(),
                    Color32::WHITE,
                );
            }
        }
        if let Some(h) = self.waypoints.home {
            let c = pos(h[0] as f32 + 0.5, h[2] as f32 + 0.5, &view, rect.min, PIXEL);
            if rect.contains(c) {
                marker(&clip, c, Color32::from_rgb(110, 200, 255));
                clip.text(
                    c + egui::vec2(8., -2.),
                    Align2::LEFT_CENTER,
                    tr("desk.map.home"),
                    font.clone(),
                    Color32::WHITE,
                );
            }
        }
        self.draw_docks(&clip, &view, rect, info);
        let me = pos(info.pos.x as f32, info.pos.z as f32, &view, rect.min, PIXEL);
        if rect.contains(me) {
            arrow(&clip, me, info.yaw, 9.);
        }
        let mut line = tr_args(
            "desk.map.you",
            &[
                ("x", &format!("{:.0}", info.pos.x)),
                ("y", &format!("{:.0}", info.pos.y)),
                ("z", &format!("{:.0}", info.pos.z)),
            ],
        );
        if let Some(world) = self.hover_world(screen.width(), screen.height(), info) {
            let pointer = tr_args(
                "desk.map.pointer",
                &[
                    ("x", &format!("{:.0}", world.0)),
                    ("z", &format!("{:.0}", world.1)),
                ],
            );
            line += &format!("    {pointer}");
        }
        let scale = tr_args("desk.map.scale", &[("n", &self.map.scale.to_string())]);
        let hint = format!("{line}    {scale}    {}", tr("desk.map.controls"));
        p.text(
            Pos2::new(screen.center().x, rect.bottom() + 10.),
            Align2::CENTER_TOP,
            hint,
            FontId::proportional(15.),
            Color32::from_gray(230),
        );
    }

    /// 鼠标指着的世界坐标（x, z），不在地图上时为 `None`。
    pub fn hover_world(&self, sw: f32, sh: f32, info: &HudInfo) -> Option<(f32, f32)> {
        let (mx, my) = self.map.hover?;
        let (x, y, w, h) = full_rect((sw, sh));
        if mx < x || my < y || mx >= x + w || my >= y + h {
            return None;
        }
        let center = (
            info.pos.x as f32 + self.map.pan.0,
            info.pos.z as f32 + self.map.pan.1,
        );
        let view = Viewport::new(
            center,
            self.map.scale,
            ((w / PIXEL) as u32, (h / PIXEL) as u32),
        );
        Some(view.to_world((mx - x) / PIXEL, (my - y) / PIXEL))
    }

    /// 右键点地图：在指针处加一个路标，高度取那一列已知的地表。返回提示。
    pub fn waypoint_at_hover(&mut self, screen: (f32, f32), info: &HudInfo) -> Option<String> {
        let (wx, wz) = self.hover_world(screen.0, screen.1, info)?;
        let (x, z) = (wx.floor() as i32, wz.floor() as i32);
        let y = self
            .cache
            .get(x, z)
            .map_or(info.pos.y.floor() as i32, |c| c.height + 1);
        let name = (1..)
            .map(|n| format!("路标{n}"))
            .find(|n| self.waypoints.find(n).is_none())?;
        if let Err(e) = self.waypoints.add(&name, [x, y, z]) {
            return Some(e);
        }
        Some(tr_args(
            "desk.map.added",
            &[
                ("name", &name),
                ("x", &x.to_string()),
                ("y", &y.to_string()),
                ("z", &z.to_string()),
            ],
        ))
    }
}
