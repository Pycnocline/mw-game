//! 坐骑：在地上走，遇到一格高的坎自己跨上去，按跳跃键起跳。

use crate::GRAVITY;
use glam::{DVec3, Vec3};
use mw_player::collide::{sweep, Aabb};
use mw_player::VoxelView;

/// 坐骑的尺寸与手感参数。速度单位 格/秒，加速度 格/秒²。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MountParams {
    /// 身体半宽。
    pub half_width: f32,
    /// 身体高度。
    pub height: f32,
    /// 最高前进速度。
    pub speed: f32,
    /// 最高后退速度。
    pub back_speed: f32,
    /// 起步与刹车加速度。
    pub accel: f32,
    /// 转向角速度，弧度/秒。
    pub turn_rate: f32,
    /// 重力加速度。
    pub gravity: f32,
    /// 起跳的竖直速度。
    pub jump_speed: f32,
    /// 能直接跨上的最大高度。
    pub step_up: f32,
}

impl Default for MountParams {
    fn default() -> Self {
        Self {
            half_width: 0.45,
            height: 1.1,
            speed: 7.5,
            back_speed: 2.5,
            accel: 20.0,
            turn_rate: 2.6,
            gravity: GRAVITY,
            // 重力 20 下跳到约 1.45 格高。
            jump_speed: 7.6,
            step_up: 1.0,
        }
    }
}

/// 一次驾驭输入。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MountDrive {
    /// -1..=1，正为前进。
    pub throttle: f32,
    /// -1..=1，正为右转。
    pub turn: f32,
    /// 跳跃键按着。
    pub jump: bool,
}

/// 一只坐骑的运动状态。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mount {
    /// 脚底中心。
    pub pos: DVec3,
    /// 朝向，弧度。
    pub yaw: f32,
    /// 沿朝向的速度，倒退为负。
    pub speed: f32,
    /// 竖直速度。
    pub fall: f32,
    /// 上一步是否踩在地上。
    pub grounded: bool,
}

/// 单次积分步长上限。
const MAX_STEP: f32 = 1.0 / 60.0;
/// 单次调用最多补算的时间。
const MAX_FRAME: f32 = 0.25;

impl Mount {
    /// 站在 `pos`、朝 `yaw` 的静止坐骑。
    pub fn new(pos: impl Into<DVec3>, yaw: f32) -> Self {
        Self {
            pos: pos.into(),
            yaw,
            speed: 0.0,
            fall: 0.0,
            grounded: false,
        }
    }

    /// 身体碰撞盒。
    pub fn aabb(&self, p: &MountParams) -> Aabb {
        Aabb::from_feet(self.pos, p.half_width, p.height)
    }

    /// 推进 `dt` 秒。
    pub fn step<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        p: &MountParams,
        drive: MountDrive,
        dt: f32,
    ) {
        let mut left = dt.clamp(0.0, MAX_FRAME);
        while left > 0.0 {
            let h = left.min(MAX_STEP);
            self.substep(v, p, drive, h);
            left -= h;
        }
    }

    fn substep<V: VoxelView + ?Sized>(&mut self, v: &V, p: &MountParams, d: MountDrive, dt: f32) {
        self.yaw = (self.yaw + d.turn.clamp(-1.0, 1.0) * p.turn_rate * dt)
            .rem_euclid(std::f32::consts::TAU);
        let throttle = d.throttle.clamp(-1.0, 1.0);
        let top = if throttle >= 0.0 {
            p.speed
        } else {
            p.back_speed
        };
        self.speed += (throttle * top - self.speed).clamp(-p.accel * dt, p.accel * dt);

        if d.jump && self.grounded {
            self.fall = p.jump_speed;
        }
        self.fall = (self.fall - p.gravity * dt).max(-30.0);
        let dy = self.fall * dt;
        let got = sweep(v, &self.aabb(p), 1, f64::from(dy));
        self.pos.y += got;
        let hit = (got - f64::from(dy)).abs() > 1e-6;
        self.grounded = hit && dy < 0.0;
        if hit {
            self.fall = 0.0;
        }

        let (s, c) = self.yaw.sin_cos();
        let step = Vec3::new(s, 0.0, -c) * self.speed * dt;
        for axis in [0, 2] {
            let want = f64::from(step[axis]);
            let got = sweep(v, &self.aabb(p), axis, want);
            if (got - want).abs() <= 1e-5 {
                self.pos[axis] += got;
            } else if !(self.grounded && self.climb(v, p, axis, want)) {
                self.pos[axis] += got;
                self.speed *= (1.0 - 6.0 * dt).max(0.0);
            }
        }
    }

    /// 抬高一级后能走通就跨上去。
    fn climb<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        p: &MountParams,
        axis: usize,
        delta: f64,
    ) -> bool {
        let rise = f64::from(p.step_up + 0.01);
        if sweep(v, &self.aabb(p), 1, rise) < rise - 1e-5 {
            return false;
        }
        let mut lifted = *self;
        lifted.pos.y += rise;
        if (sweep(v, &lifted.aabb(p), axis, delta) - delta).abs() > 1e-5 {
            return false;
        }
        lifted.pos[axis] += delta;
        let drop = sweep(v, &lifted.aabb(p), 1, -rise);
        lifted.pos.y += drop;
        *self = lifted;
        true
    }
}
