//! 玩家身体：一个物理步内的输入、速度、重力、碰撞和状态变化。

pub(crate) use crate::body_report::{toward, toward_f};
pub use crate::body_report::{Landing, StepReport};
use crate::cell::cell_at;
use crate::climb;
use crate::collide::{any_solid, body_liquid, liquid_at_medium, supported, sweep, Aabb};
use crate::config::PlayerConfig;
use crate::cruise::Drive;
use crate::inertia::{horizontal, Footing, Walk};
use crate::input::MoveInput;
use crate::movement::{move_horizontal, stride};
use crate::swim;
use crate::voxel::{Medium, VoxelView};
use glam::{DVec3, Vec2, Vec3};
use mw_physics::ContactResult;

#[derive(Clone, Debug)]
pub struct Body {
    /// 脚底中心。
    pub pos: DVec3,
    pub vel: Vec3,
    pub on_ground: bool,
    pub in_liquid: bool,
    pub head_in_liquid: bool,
    pub in_lava: bool,
    pub head_in_lava: bool,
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
    /// 最近一次地面接触与摩擦求解结果（非地面时为 `None`）。
    pub contact: Option<ContactResult>,
    pub(crate) apex_y: f64,
    coyote: f32,
    buffer: f32,
    repeat: f32,
    pub(crate) jump_down: bool,
    /// 上一步想走但被挡住，在梯子上即向上爬。
    pub(crate) pushing: bool,
}

impl Body {
    pub fn new(pos: impl Into<DVec3>, cfg: &PlayerConfig) -> Self {
        let pos = pos.into();
        Self {
            pos,
            vel: Vec3::ZERO,
            on_ground: false,
            in_liquid: false,
            head_in_liquid: false,
            in_lava: false,
            head_in_lava: false,
            crouching: false,
            sprinting: false,
            eye_height: cfg.eye_height,
            fov_boost: 0.0,
            flying: false,
            can_fly: false,
            drive: Drive::default(),
            contact: None,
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

    pub fn eye(&self) -> DVec3 {
        self.pos + DVec3::Y * f64::from(self.eye_height)
    }

    pub fn step<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        c: &PlayerConfig,
        yaw: f32,
        i: &MoveInput,
        dt: f32,
    ) -> StepReport {
        self.step_with_pitch(v, c, yaw, 0.0, i, dt)
    }

    pub fn step_with_pitch<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        c: &PlayerConfig,
        yaw: f32,
        pitch: f32,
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
        let (was_ground, was_liquid) = (self.on_ground, self.in_liquid);
        if i.sneak {
            self.crouching = true;
        } else if self.crouching && !any_solid(v, &Aabb::from_feet(self.pos, c.radius, c.height)) {
            self.crouching = false;
        }
        let (body_med, shallow) = body_liquid(v, self.pos);
        let head_med = liquid_at_medium(v, self.eye());
        self.in_liquid = body_med.is_some();
        self.head_in_liquid = head_med.is_some();
        self.in_lava = body_med == Some(Medium::Lava);
        self.head_in_lava = head_med == Some(Medium::Lava);
        rep.entered_liquid = self.in_liquid && !was_liquid;
        rep.left_liquid = !self.in_liquid && was_liquid;

        let (s, co) = yaw.sin_cos();
        let raw = Vec3::new(s, 0.0, -co) * i.forward + Vec3::new(co, 0.0, s) * i.right;
        let amount = raw.length().min(1.0);
        let wish = Vec2::new(raw.x, raw.z).normalize_or_zero();
        let moving = amount > 1e-3;
        let feel = body_med.map(|med| c.liquid_feel(med));
        let allow_sprint = feel.is_none_or(|f| f.allow_sprint);
        self.sprinting = i.sprint && i.forward > 0.1 && !self.crouching && allow_sprint;
        let speed = if let Some(f) = feel {
            swim::horizontal_speed(c, f, self.sprinting, pitch, i, amount)
        } else {
            let base = match (self.crouching, self.sprinting) {
                (true, _) => c.crouch_speed,
                (_, true) => c.sprint_speed,
                _ => c.walk_speed,
            };
            let shallow_scale = if shallow {
                c.shallow_water_speed_scale
            } else {
                1.0
            };
            base * amount * c.speed_scale * c.gear_scale * shallow_scale
        };
        let ladder = climb::on_ladder(v, &self.aabb(c));
        let footing = if let Some(f) = feel {
            let at = cell_at(self.pos + DVec3::Y * 0.4);
            Footing::Liquid {
                current: v.current(at) * c.current_push,
                accel: f.accel,
                friction: f.friction,
            }
        } else if self.on_ground {
            let under = cell_at(self.pos - DVec3::Y * 0.05);
            Footing::Ground {
                material: v.material(under),
                speed_scale: c.surface(v.surface(under)).speed,
                normal: Vec3::Y,
                down,
                gravity: c.gravity,
            }
        } else if ladder {
            Footing::Ladder
        } else {
            Footing::Air
        };
        let walk = Walk {
            vel: Vec2::new(self.vel.x, self.vel.z),
            wish,
            speed,
        };
        let (h, contact) = horizontal(c, walk, footing, dt);
        self.contact = contact;
        // 地面分支已在库仑接触求解中计入重力切向分量，其余自由状态继续受水平重力分量驱动。
        let pull = if self.in_liquid || self.on_ground {
            0.0
        } else {
            c.gravity * dt
        };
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
        if let Some(f) = feel {
            self.vel.y = swim::step_vertical(
                self.vel.y,
                c,
                f,
                self.sprinting,
                self.head_in_liquid,
                rep.entered_liquid,
                pitch,
                i,
                dt,
            );
        } else if ladder {
            // 一把抓住：掉得再快也先收到下滑速度，然后再缓缓改变。
            let grabbed = self.vel.y.max(-c.climb_speed);
            let want = climb::speed(c, i, self.pushing);
            self.vel.y = toward_f(grabbed, want, c.climb_accel * dt);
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

        // 滑翔：离地下落时限住下落速度、朝视线水平前进，坠落高度从当前位置重新算。
        if let Some((fall, forward)) = c.glide {
            if !was_ground && !self.in_liquid && !ladder && self.vel.y < 0.0 {
                self.vel = Vec3::new(s * forward, self.vel.y.max(-fall), -co * forward);
                self.apex_y = self.pos.y;
            }
        }

        let dy = self.vel.y * dt;
        let ay = sweep(v, &self.aabb(c), 1, f64::from(dy));
        self.pos.y += ay;
        if (ay - f64::from(dy)).abs() > 1e-6 {
            if dy < 0.0 && !was_ground && !self.in_liquid {
                rep.landed = Some(Landing {
                    fall: (self.apex_y - self.pos.y) as f32,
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
        if let Some(f) = feel.filter(|_| i.jump && (res.blocked[0] || res.blocked[1])) {
            self.vel.y = self.vel.y.max(f.exit_speed);
        }

        self.on_ground = self.vel.y <= 0.0 && supported(v, &self.aabb(c), 0.003);
        let held = self.on_ground || self.in_liquid || climb::on_ladder(v, &self.aabb(c));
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
