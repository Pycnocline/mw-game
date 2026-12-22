//! 远端玩家的身体与头顶姓名。模型使用世界坐标和场景深度，姓名与模型共用相机矩阵。
use crate::{view::Lens, Frame, Renderer};
use egui::{Color32, FontId, Rect};
use glam::{Quat, Vec3};
use mw_scene::scene::Cube;

/// 单帧只读的玩家形象。身体随水平朝向转动，头盔和面罩另随视线俯仰。
pub struct Avatar<'a> {
    /// 世界内稳定编号，用于选择衣服配色。
    pub id: u64,
    /// 脚底中心。
    pub feet: Vec3,
    /// 脚下的地面怎么歪：站在会转的结构上时头朝哪，平地是不转。
    pub turn: Quat,
    /// 水平角，弧度，绕脚下地面的上方。
    pub yaw: f32,
    /// 俯仰角，弧度。
    pub pitch: f32,
    /// 左右肢体反向摆动的角度，弧度。
    pub swing: f32,
    /// 遮挡、太远时不绘制姓名。
    pub label: Option<&'a str>,
}

impl Renderer {
    /// 替换即将提交的这一帧的玩家模型。提交后清空，避免离线或返回标题时残留。
    pub fn set_players(&mut self, players: &[Avatar<'_>]) {
        self.avatars.clear();
        for player in players {
            player.append(&mut self.avatars);
        }
    }

    /// 给即将提交的这一帧再加一些转过的小方块，尺寸是转之前的。要在 [`Self::set_players`] 之后调用。
    pub fn add_turned(&mut self, cubes: &[(Cube, Quat)]) {
        self.avatars.extend_from_slice(cubes);
    }
}

impl Avatar<'_> {
    fn append(&self, out: &mut Vec<(Cube, Quat)>) {
        let body = self.turn * Quat::from_rotation_y(-self.yaw);
        let head = body * Quat::from_rotation_x(self.pitch);
        let color = [0x2a9995, 0xe9954e, 0x6d7edd, 0xac5889][self.id as usize % 4];
        let mut part = |base: Vec3, offset: Vec3, size, color, q: Quat| {
            let center = (self.feet + body * base + q * offset).to_array();
            out.push((
                Cube {
                    center,
                    size,
                    color,
                    glow: 0.12,
                },
                q,
            ));
        };
        let helmet = Vec3::Y * 1.565;
        part(helmet, Vec3::ZERO, [0.47, 0.47, 0.45], 0xebded1, head);
        part(
            helmet,
            Vec3::new(0., 0.025, -0.225),
            [0.41, 0.2, 0.042],
            0x173951,
            head,
        );
        part(
            helmet,
            Vec3::new(-0.065, 0.06, -0.25),
            [0.19, 0.032, 0.01],
            0x99e6ed,
            head,
        );
        part(Vec3::Y * 1.025, Vec3::ZERO, [0.46, 0.64, 0.32], color, body);
        part(
            Vec3::Y * 1.28,
            Vec3::ZERO,
            [0.49, 0.09, 0.35],
            0xf4c56e,
            body,
        );
        part(
            Vec3::new(0., 1.04, 0.197),
            Vec3::ZERO,
            [0.35, 0.47, 0.14],
            0x33495e,
            body,
        );
        for side in [-1., 1.] {
            let hip = Vec3::new(0.122 * side, 0.74, 0.);
            let leg = body * Quat::from_rotation_x(side * self.swing);
            part(hip, Vec3::Y * (-0.315), [0.223, 0.63, 0.255], 0x405570, leg);
            part(
                hip,
                Vec3::new(0., -0.655, -0.028),
                [0.235, 0.17, 0.328],
                0x233441,
                leg,
            );
            let shoulder = Vec3::new(0.328 * side, 1.29, 0.);
            let arm = body * Quat::from_rotation_x(-side * self.swing);
            part(
                shoulder,
                Vec3::Y * (-0.215),
                [0.175, 0.515, 0.245],
                color,
                arm,
            );
            part(
                shoulder,
                Vec3::Y * (-0.56),
                [0.177, 0.185, 0.22],
                0x2d4255,
                arm,
            );
        }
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
        let point = camera * (player.feet - frame.eye + player.turn * Vec3::Y * 1.99).extend(1.);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feet_grounded_and_visor_follows_look() {
        let feet = Vec3::new(30., 3., -7.);
        let avatar = Avatar {
            id: 1,
            feet,
            turn: Quat::IDENTITY,
            yaw: std::f32::consts::FRAC_PI_2,
            pitch: 0.5,
            swing: 0.,
            label: None,
        };
        let mut model = Vec::new();
        avatar.append(&mut model);
        let dir = model[1].1 * Vec3::NEG_Z;
        assert!(dir.abs_diff_eq(Vec3::new(0.5f32.cos(), 0.5f32.sin(), 0.), 0.0001));
        assert!(model[1].0.center[0] > feet.x);
        let min = model
            .iter()
            .map(|(c, _)| c.center[1] - c.size[1] * 0.5)
            .fold(f32::INFINITY, f32::min);
        assert!((min - feet.y).abs() < 0.0001);
    }

    #[test]
    fn standing_on_the_far_side_of_a_ring_hangs_head_down() {
        let mut model = Vec::new();
        let feet = Vec3::new(1., 90., 2.);
        let over = Avatar {
            id: 1,
            feet,
            turn: Quat::from_rotation_z(std::f32::consts::PI),
            yaw: 0.,
            pitch: 0.,
            swing: 0.,
            label: None,
        };
        over.append(&mut model);
        assert!(model.iter().all(|(c, _)| c.center[1] < feet.y));
        // 面朝北不变，左右换了边。
        assert!((model[1].1 * Vec3::NEG_Z).abs_diff_eq(Vec3::NEG_Z, 0.0001));
    }
}
