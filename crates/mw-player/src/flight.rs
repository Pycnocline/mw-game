//! 飞行：创造模式下不受重力的移动。空格上升、潜行下降，落到地面自动结束。

use crate::body::{toward, toward_f, Body, StepReport};
use crate::collide::{liquid_at_medium, supported, sweep, Aabb};
use crate::config::PlayerConfig;
use crate::cruise::Drive;
use crate::input::MoveInput;
use crate::movement::{move_horizontal, stride};
use crate::voxel::Medium;
use crate::voxel::VoxelView;
use glam::{DVec3, Vec2, Vec3};

impl Body {
    /// 飞行中的一个物理步。由 [`Body::step`] 在 `flying` 时调用。
    pub(crate) fn fly_step<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        c: &PlayerConfig,
        yaw: f32,
        i: &MoveInput,
        dt: f32,
    ) -> StepReport {
        let rep = StepReport::default();
        self.crouching = false;
        let body_med = liquid_at_medium(v, self.pos + DVec3::Y * 0.4);
        let head_med = liquid_at_medium(v, self.eye());
        self.in_liquid = body_med.is_some();
        self.head_in_liquid = head_med.is_some();
        self.in_lava = body_med == Some(Medium::Lava);
        self.head_in_lava = head_med == Some(Medium::Lava);

        let (s, co) = yaw.sin_cos();
        let raw = Vec3::new(s, 0.0, -co) * i.forward + Vec3::new(co, 0.0, s) * i.right;
        let amount = raw.length().min(1.0);
        let wish = Vec2::new(raw.x, raw.z).normalize_or_zero();
        let moving = amount > 1e-3;
        self.sprinting = i.sprint && !i.sneak;
        let top = if self.sprinting {
            c.fly_sprint_speed
        } else {
            c.fly_speed
        };
        let boost = match self.drive {
            Drive::Scale(k) => k,
            Drive::Dash(_) => 1.0,
        };
        let top = top * c.speed_scale * boost;
        let h = Vec2::new(self.vel.x, self.vel.z);
        // 加减速跟着当前速度放大，高速时刹车不会滑出几十格。
        let gain = (self.vel.length().max(top) / c.fly_speed).max(1.0);
        let rate = if moving { c.fly_accel } else { c.fly_friction };
        // 冲刺那种高速按指数再刹一把，免得松手后滑出几十格。
        let over = (h.length() - c.fly_sprint_speed.max(top)).max(0.0) * c.fly_brake;
        let h = toward(h, wish * top * amount, (rate * gain + over) * dt);
        self.vel.x = h.x;
        self.vel.z = h.y;

        let lift = f32::from(i.jump) - f32::from(i.sneak);
        let sprint = if self.sprinting { 2.0 } else { 1.0 };
        let vy = lift * c.fly_vertical_speed * c.speed_scale * sprint * boost;
        self.vel.y = toward_f(self.vel.y, vy, c.fly_vertical_accel * gain * dt);
        self.jump_down = i.jump;
        if let Drive::Dash(v) = self.drive {
            self.vel = v;
        }

        let dy = self.vel.y * dt;
        let ay = sweep(v, &self.aabb(c), 1, f64::from(dy));
        self.pos.y += ay;
        if (ay - f64::from(dy)).abs() > 1e-6 {
            self.vel.y = 0.0;
        }
        let d = stride(v, self.pos, self.vel, dt);
        let (res, _) = move_horizontal(v, c, self.pos, c.height, d, false, false);
        self.pos = res.pos;
        if res.blocked[0] {
            self.vel.x = 0.0;
        }
        if res.blocked[1] {
            self.vel.z = 0.0;
        }

        self.on_ground = supported(v, &Aabb::from_feet(self.pos, c.radius, c.height), 0.003);
        // 向下飞到地面就落地，结束飞行。
        if self.on_ground && i.sneak {
            self.flying = false;
        }
        self.apex_y = self.pos.y;
        self.eye_height = toward_f(self.eye_height, c.eye_height, c.eye_speed * dt);
        let fov = if self.sprinting && moving { 1.0 } else { 0.0 };
        self.fov_boost = toward_f(self.fov_boost, fov, c.fov_rate * dt);
        rep
    }
}
