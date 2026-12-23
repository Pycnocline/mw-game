//! 远端玩家的头顶姓名，和叠在场景里的转向小方块。身体走体素渲染器的动态网格，见
//! `mw_scene::voxel::figure`。
use crate::{view::Lens, Frame, Renderer};
use egui::{Color32, FontId, Rect};
use glam::{DVec3, Quat, Vec3};
use mw_scene::scene::Cube;

/// 一名玩家头顶的姓名挂在哪。
pub struct Avatar<'a> {
    /// 脚底中心。
    pub feet: DVec3,
    /// 脚下的地面怎么歪：站在会转的结构上时头朝哪，平地是不转。
    pub turn: Quat,
    /// 遮挡、太远时不绘制姓名。
    pub label: Option<&'a str>,
}

impl Renderer {
    /// 给即将提交的这一帧加一些转过的小方块，尺寸是转之前的。提交后清空。
    pub fn add_turned(&mut self, cubes: &[(Cube, Quat)]) {
        self.avatars.extend_from_slice(cubes);
    }
}

/// 将可见姓名投影到界面。使用当前帧视野、窗口宽高比和远裁剪面。
pub fn draw_names(ctx: &egui::Context, frame: &Frame<'_>, players: &[Avatar<'_>]) {
    if players.is_empty() {
        return;
    }
    let screen = ctx.viewport_rect();
    // 以视点为原点算，离世界原点很远时名字也不抖。
    let camera = Lens::new(frame, [screen.width() as u32, screen.height() as u32]).eye_proj();
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Background,
        "players".into(),
    ));
    for player in players {
        let Some(name) = player.label else {
            continue;
        };
        let point = camera
            * ((player.feet - frame.eye).as_vec3() + player.turn * Vec3::Y * 1.99).extend(1.);
        if point.w <= 0. || point.z < 0. || point.z > point.w {
            continue;
        }
        let uv = point.truncate() / point.w;
        if uv.x.abs() > 1. || uv.y.abs() > 1. {
            continue;
        }
        let center =
            screen.center() + egui::vec2(uv.x * screen.width(), -uv.y * screen.height()) * 0.5;
        let text =
            painter.layout_no_wrap(name.to_owned(), FontId::proportional(14.), Color32::WHITE);
        let rect = Rect::from_center_size(center, text.size());
        painter.rect_filled(
            rect.expand2(egui::vec2(6., 2.)),
            4.,
            Color32::from_black_alpha(175),
        );
        painter.galley(rect.min, text, Color32::WHITE);
    }
}
