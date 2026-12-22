//! 水平惯性：这一步结束时身体带着多快的水平速度。
//!
//! 边界：只根据上一步的速度、想走的速度和脚下的环境给出新速度，不移动身体、不做碰撞。
//! 数值都在 [`PlayerConfig`] 里。爆炸、下车等外力直接加到 [`crate::Body::vel`] 上，
//! 之后由这里的摩擦和阻力慢慢消掉。

use crate::body::toward;
use crate::config::PlayerConfig;
use crate::voxel::Surface;
use glam::Vec2;

/// 身体此刻靠什么改变速度。
#[derive(Clone, Copy, Debug)]
pub(crate) enum Footing {
    /// 在水里，带着水流的速度。
    Water(Vec2),
    /// 站在地上。
    Ground(Surface),
    /// 抓着梯子。
    Ladder,
    /// 悬空，或脚下斜得站不住。
    Air,
}

pub(crate) struct Walk {
    /// 上一步的水平速度。
    pub vel: Vec2,
    /// 想走的方向（单位向量或零）。
    pub wish: Vec2,
    /// 想走多快。
    pub speed: f32,
    pub crouching: bool,
}

pub(crate) fn horizontal(c: &PlayerConfig, w: Walk, on: Footing, dt: f32) -> Vec2 {
    let moving = w.speed > 1e-3 && w.wish != Vec2::ZERO;
    let target = if moving { w.wish * w.speed } else { Vec2::ZERO };
    // 比想走的还快（松手、疾跑转步行、被炸飞落地）时靠阻力减速，否则靠自己蹬。
    let slowing = !moving || w.vel.length() > target.length() + 0.1;
    match on {
        Footing::Water(current) => {
            let rate = if moving {
                c.water_accel
            } else {
                c.water_friction
            };
            toward(w.vel, target + current, rate * dt)
        }
        Footing::Ground(surface) => {
            let feel = c.surface(surface);
            let rate = if slowing {
                let crouch = if w.crouching { c.crouch_brake } else { 1.0 };
                c.ground_friction * feel.friction * crouch
            } else {
                c.ground_accel * feel.accel
            };
            toward(w.vel, target * feel.speed, rate * dt)
        }
        Footing::Ladder => {
            let rate = if slowing {
                c.ground_friction
            } else {
                c.ground_accel
            };
            toward(w.vel, target, rate * dt)
        }
        Footing::Air => {
            // 起跳时多快就保持多快，方向键只能小幅修正，不能越修越快。
            if !moving {
                return toward(w.vel, Vec2::ZERO, c.air_drag * dt);
            }
            let cap = w.vel.length().max(w.speed);
            let next = w.vel + w.wish * (c.air_accel * dt);
            next.clamp_length_max(cap)
        }
    }
}
