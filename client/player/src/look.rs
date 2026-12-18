use crate::config::PlayerConfig;
use glam::{Vec2, Vec3};
use std::f32::consts::TAU;

/// 视角。偏航 0 朝 -Z，偏航增大向右转；俯仰向上为正。
#[derive(Clone, Copy, Debug, Default)]
pub struct Look {
    pub yaw: f32,
    pub pitch: f32,
}

impl Look {
    /// 应用一帧鼠标增量（像素）。向右移动右转，向下移动低头。
    pub fn apply(&mut self, delta: Vec2, cfg: &PlayerConfig) {
        self.yaw = (self.yaw + delta.x * cfg.sensitivity).rem_euclid(TAU);
        self.pitch =
            (self.pitch - delta.y * cfg.sensitivity).clamp(-cfg.pitch_limit, cfg.pitch_limit);
    }

    pub fn direction(&self) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(s * cp, sp, -c * cp)
    }
}
