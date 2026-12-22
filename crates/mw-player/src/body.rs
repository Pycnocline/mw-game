//! 玩家身体：一个物理步内的输入、速度、重力、碰撞和状态变化。

use crate::climb;
use crate::collide::{any_solid, liquid_at, supported, sweep, Aabb};
use crate::config::PlayerConfig;
use crate::cruise::Drive;
use crate::input::MoveInput;
use crate::movement::{grips, move_horizontal, stride};
use crate::voxel::VoxelView;
use glam::{Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    /// 自最高点下落的距离。
    pub fall: f32,
    /// 触地瞬间的竖直速度（正数）。
    pub speed: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StepReport {
    pub jumped: bool,
    pub landed: Option<Landing>,
    pub entered_liquid: bool,
    pub left_liquid: bool,
    pub stepped_up: bool,
}

impl StepReport {
    pub fn merge(&mut self, o: StepReport) {
        self.jumped |= o.jumped;
        self.landed = o.landed.or(self.landed);
        self.entered_liquid |= o.entered_liquid;
        self.left_liquid |= o.left_liquid;
        self.stepped_up |= o.stepped_up;
    }
}

#[derive(Clone, Debug)]
pub struct Body {
    /// 脚底中心。
    pub pos: Vec3,
    pub vel: Vec3,
    pub on_ground: bool,
    pub in_liquid: bool,
    pub head_in_liquid: bool,
    pub crouching: bool,
    pub sprinting: bool,
    pub eye_height: f32,
    pub fov_boost: f32,
    /// 正在飞行：不受重力，空格上升、潜行下降。只有 `can_fly` 为真时才能进入。
    pub flying: bool,
    /// 当前模式允许飞行（创造模式）。关掉时立刻落下。
    pub can_fly: bool,
    /// 本帧飞行的速度指令，由 [`crate::Cruise`] 给出。
    pub drive: Drive,
    pub(crate) apex_y: f32,
    coyote: f32,
    buffer: f32,
    repeat: f32,
    pub(crate) jump_down: bool,
    /// 上一步想走但被挡住，在梯子上即向上爬。
    pub(crate) pushing: bool,
}

pub(crate) fn toward(cur: Vec2, target: Vec2, max: f32) -> Vec2 {
    let d = target - cur;
    let len = d.length();
    if len <= max {
        target
    } else {
        cur + d / len * max
    }
}

pub(crate) fn toward_f(cur: f32, target: f32, max: f32) -> f32 {
    cur + (target - cur).clamp(-max, max)
}

impl Body {
    pub fn new(pos: Vec3, cfg: &PlayerConfig) -> Self {
        Self {
            pos,
            vel: Vec3::ZERO,
            on_ground: false,
            in_liquid: false,
            head_in_liquid: false,
            crouching: false,
            sprinting: false,
            eye_height: cfg.eye_height,
            fov_boost: 0.0,
            flying: false,
            can_fly: false,
            drive: Drive::default(),
            apex_y: pos.y,
            coyote: 0.0,
            buffer: 0.0,
            repeat: 0.0,
            jump_down: false,
            pushing: false,
        }
    }

    pub fn aabb(&self, cfg: &PlayerConfig) -> Aabb {
        let h = if self.crouching {
            cfg.crouch_height
        } else {
            cfg.height
        };
        Aabb::from_feet(self.pos, cfg.radius, h)
    }

    pub fn eye(&self) -> Vec3 {
        self.pos + Vec3::Y * self.eye_height
    }

    pub fn step<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        c: &PlayerConfig,
        yaw: f32,
        i: &MoveInput,
        dt: f32,
    ) -> StepReport {
        if !self.can_fly {
            self.flying = false;
        }
        if self.flying {
            return self.fly_step(v, c, yaw, i, dt);
        }
        let down = v.down();
        let mut rep = StepReport::default();
        let was_ground = self.on_ground;
        let was_liquid = self.in_liquid;
        if i.sneak {
            self.crouching = true;
        } else if self.crouching && !any_solid(v, &Aabb::from_feet(self.pos, c.radius, c.height)) {
            self.crouching = false;
        }
        self.in_liquid = liquid_at(v, self.pos + Vec3::Y * 0.4);
        self.head_in_liquid = liquid_at(v, self.eye());
        rep.entered_liquid = self.in_liquid && !was_liquid;
        rep.left_liquid = !self.in_liquid && was_liquid;

        let (s, co) = yaw.sin_cos();
        let raw = Vec3::new(s, 0.0, -co) * i.forward + Vec3::new(co, 0.0, s) * i.right;
        let amount = raw.length().min(1.0);
        let wish = Vec2::new(raw.x, raw.z).normalize_or_zero();
        let moving = amount > 1e-3;
        self.sprinting = i.sprint && i.forward > 0.1 && !self.crouching;
        let speed = match (self.in_liquid, self.crouching, self.sprinting) {
            (true, _, true) => c.swim_sprint_speed,
            (true, _, false) => c.swim_speed,
            (_, true, _) => c.crouch_speed,
            (_, _, true) => c.sprint_speed,
            _ => c.walk_speed,
        } * amount
            * c.speed_scale
            * c.gear_scale;
        let h = Vec2::new(self.vel.x, self.vel.z);
        let target = wish * speed;
        let h = if self.in_liquid {
            toward(
                h,
                target,
                if moving {
                    c.water_accel
                } else {
                    c.water_friction
                } * dt,
            )
        } else if self.on_ground && grips(down) {
            toward(
                h,
                target,
                if moving {
                    c.ground_accel
                } else {
                    c.ground_friction
                } * dt,
            )
        } else {
            let cap = h.length().max(speed);
            let mut n = h + wish * (c.air_accel * dt);
            if n.length() > cap {
                n = n.normalize() * cap;
            }
            if moving {
                n
            } else {
                toward(n, Vec2::ZERO, c.air_drag * dt)
            }
        };
        // 站得住的坡上由摩擦抵消斜向的重力，其余情况顺着真正的下方滑。
        let held = self.in_liquid || (self.on_ground && grips(down));
        let pull = if held { 0.0 } else { c.gravity * dt };
        self.vel.x = h.x + down.x * pull;
        self.vel.z = h.y + down.z * pull;

        let pressed = i.jump && !self.jump_down;
        self.jump_down = i.jump;
        self.buffer = if pressed {
            c.jump_buffer
        } else {
            (self.buffer - dt).max(0.0)
        };
        self.coyote = if self.on_ground {
            c.coyote_time
        } else {
            (self.coyote - dt).max(0.0)
        };
        self.repeat = (self.repeat - dt).max(0.0);
        if self.in_liquid {
            let up = if !i.jump {
                -c.sink_speed
            } else if self.head_in_liquid {
                c.swim_up_speed
            } else {
                0.0
            };
            self.vel.y = toward_f(self.vel.y, up, c.water_vertical_accel * dt);
        } else if climb::on_ladder(v, self.pos) {
            self.vel.y = climb::speed(c, i, self.pushing);
        } else {
            let can = (self.on_ground || self.coyote > 0.0) && self.repeat == 0.0;
            if can && (self.buffer > 0.0 || (i.jump && self.on_ground)) {
                self.vel.y = c.jump_speed;
                self.buffer = 0.0;
                self.coyote = 0.0;
                self.repeat = c.jump_repeat;
                self.on_ground = false;
                rep.jumped = true;
            } else {
                self.vel.y = (self.vel.y + down.y * c.gravity * dt).max(-c.terminal_speed);
            }
        }

        let dy = self.vel.y * dt;
        let ay = sweep(v, &self.aabb(c), 1, dy);
        self.pos.y += ay;
        if (ay - dy).abs() > 1e-6 {
            if dy < 0.0 && !was_ground && !self.in_liquid {
                rep.landed = Some(Landing {
                    fall: self.apex_y - self.pos.y,
                    speed: -self.vel.y,
                });
            }
            self.vel.y = 0.0;
        }

        let h = if self.crouching {
            c.crouch_height
        } else {
            c.height
        };
        let guard = self.crouching && was_ground && !self.in_liquid;
        let can_step = (was_ground || self.in_liquid) && self.vel.y <= 0.0;
        let d = stride(v, self.pos, self.vel, dt);
        let (res, stepped) = move_horizontal(v, c, self.pos, h, d, guard, can_step);
        self.pos = res.pos;
        rep.stepped_up = stepped;
        self.pushing = moving && (res.blocked[0] || res.blocked[1]);
        if res.blocked[0] {
            self.vel.x = 0.0;
        }
        if res.blocked[1] {
            self.vel.z = 0.0;
        }
        if self.in_liquid && i.jump && (res.blocked[0] || res.blocked[1]) {
            self.vel.y = self.vel.y.max(c.water_exit_speed);
        }

        self.on_ground = self.vel.y <= 0.0 && supported(v, &self.aabb(c), 0.003);
        let held = self.on_ground || self.in_liquid || climb::on_ladder(v, self.pos);
        self.apex_y = if held {
            self.pos.y
        } else {
            self.apex_y.max(self.pos.y)
        };
        let eye = if self.crouching {
            c.crouch_eye_height
        } else {
            c.eye_height
        };
        self.eye_height = toward_f(self.eye_height, eye, c.eye_speed * dt);
        let fov = if self.sprinting && moving { 1.0 } else { 0.0 };
        self.fov_boost = toward_f(self.fov_boost, fov, c.fov_rate * dt);
        rep
    }
}
