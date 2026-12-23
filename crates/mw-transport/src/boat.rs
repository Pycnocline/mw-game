//! 小船：浮在水面，前后划、左右转向；上岸只能慢慢蹭。

use crate::GRAVITY;
use glam::{DVec3, Vec3};
use mw_coord::Coord;
use mw_player::collide::{sweep, Aabb};
use mw_player::{cell_at, CellVec};
use mw_player::{Medium, VoxelView};

/// 小船的尺寸与手感参数。速度单位 格/秒，加速度 格/秒²。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoatParams {
    /// 船体半宽。
    pub half_width: f32,
    /// 船体高度。
    pub height: f32,
    /// 吃水：浮稳时船底在水面下多深。
    pub draft: f32,
    /// 水上最高前进速度。
    pub water_speed: f32,
    /// 水上最高倒退速度。
    pub reverse_speed: f32,
    /// 陆地上最高速度。
    pub land_speed: f32,
    /// 划桨加速度。
    pub accel: f32,
    /// 不划时的水阻减速度。
    pub drag: f32,
    /// 转向角速度，弧度/秒。
    pub turn_rate: f32,
    /// 离水时的重力加速度。
    pub gravity: f32,
    /// 浮力回到水面的最大竖直速度。
    pub float_speed: f32,
}

impl Default for BoatParams {
    fn default() -> Self {
        Self {
            half_width: 0.7,
            height: 0.55,
            draft: 0.25,
            water_speed: 8.0,
            reverse_speed: 2.5,
            land_speed: 0.8,
            accel: 4.0,
            drag: 1.5,
            turn_rate: 2.2,
            gravity: GRAVITY,
            float_speed: 2.0,
        }
    }
}

/// 一次划船输入，两项都取 -1..=1。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BoatDrive {
    /// 正为前进。
    pub throttle: f32,
    /// 正为右转。
    pub turn: f32,
}

/// 一条船的运动状态。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boat {
    /// 船底中心。
    pub pos: DVec3,
    /// 朝向，弧度。
    pub yaw: f32,
    /// 沿朝向的速度，倒退为负。
    pub speed: f32,
    /// 竖直速度。
    pub fall: f32,
}

/// 单次积分步长上限：更长的帧分成几步，避免穿过薄墙。
const MAX_STEP: f32 = 1.0 / 60.0;
/// 单次调用最多补算的时间，卡顿后不瞬移。
const MAX_FRAME: f32 = 0.25;

impl Boat {
    /// 放在 `pos`、朝 `yaw` 的静止小船。
    pub fn new(pos: impl Into<DVec3>, yaw: f32) -> Self {
        Self {
            pos: pos.into(),
            yaw,
            speed: 0.0,
            fall: 0.0,
        }
    }

    /// 脚下水面的高度；船底附近没有液体时为 `None`。
    pub fn water_surface<V: VoxelView + ?Sized>(&self, v: &V) -> Option<f32> {
        // 从船底下方半格找起，向上追到液柱顶。
        let mut cell = cell_at(self.pos - DVec3::Y * 0.49);
        let liquid = |c: CellVec| v.medium(c) == Medium::Liquid;
        if !liquid(cell) {
            cell.y = (self.pos.y + 0.01).floor() as Coord;
            if !liquid(cell) {
                return None;
            }
        }
        for _ in 0..4 {
            if !liquid(cell + CellVec::Y) {
                break;
            }
            cell.y += 1;
        }
        Some(cell.y as f32 + 1.0)
    }

    /// 推进 `dt` 秒。
    pub fn step<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        p: &BoatParams,
        drive: BoatDrive,
        dt: f32,
    ) {
        let mut left = dt.clamp(0.0, MAX_FRAME);
        while left > 0.0 {
            let h = left.min(MAX_STEP);
            self.substep(v, p, drive, h);
            left -= h;
        }
    }

    fn substep<V: VoxelView + ?Sized>(&mut self, v: &V, p: &BoatParams, d: BoatDrive, dt: f32) {
        let surface = self.water_surface(v);
        let throttle = d.throttle.clamp(-1.0, 1.0);
        self.yaw = (self.yaw + d.turn.clamp(-1.0, 1.0) * p.turn_rate * dt)
            .rem_euclid(std::f32::consts::TAU);

        let (top, back) = match surface {
            Some(_) => (p.water_speed, p.reverse_speed),
            None => (p.land_speed, p.land_speed),
        };
        let target = if throttle >= 0.0 {
            throttle * top
        } else {
            throttle * back
        };
        let rate = if throttle == 0.0 { p.drag } else { p.accel };
        // 上岸后很快停下。
        let rate = if surface.is_some() { rate } else { rate * 6.0 };
        self.speed += (target - self.speed).clamp(-rate * dt, rate * dt);

        match surface {
            Some(top) => {
                let want = (f64::from(top - p.draft) - self.pos.y) as f32 * 8.0;
                self.fall = want.clamp(-p.float_speed, p.float_speed);
            }
            None => self.fall = (self.fall - p.gravity * dt).max(-30.0),
        }
        let dy = self.fall * dt;
        let got = sweep(v, &self.aabb(p), 1, f64::from(dy));
        self.pos.y += got;
        if (got - f64::from(dy)).abs() > 1e-6 {
            self.fall = 0.0;
        }

        let (s, c) = self.yaw.sin_cos();
        let step = Vec3::new(s, 0.0, -c) * self.speed * dt;
        let mut blocked = false;
        for axis in [0, 2] {
            let want = f64::from(step[axis]);
            let got = sweep(v, &self.aabb(p), axis, want);
            self.pos[axis] += got;
            blocked |= (got - want).abs() > 1e-5;
        }
        if blocked {
            self.speed *= (1.0 - 6.0 * dt).max(0.0);
        }
    }

    /// 船体碰撞盒。
    pub fn aabb(&self, p: &BoatParams) -> Aabb {
        Aabb::from_feet(self.pos, p.half_width, p.height)
    }
}
