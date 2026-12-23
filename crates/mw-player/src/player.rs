//! 把时钟、视角、身体、射线、挖掘、放置和快捷栏组合成每帧一次的更新。

use crate::body::{Body, StepReport};
use crate::clock::FixedClock;
use crate::config::PlayerConfig;
use crate::cruise::{Cruise, Drive, Intent, Shape};
use crate::hotbar::Hotbar;
use crate::input::{FrameInput, MoveInput};
use crate::interact::{right_click, RepeatTimer, UseAction};
use crate::look::Look;
use crate::mining::{Mining, MiningEvent};
use crate::ray::{raycast, Hit};
use crate::taps::{DoubleTap, Sprint};
use crate::voxel::VoxelView;
use glam::{DVec3, Vec3};

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: DVec3,
    pub yaw: f32,
    pub pitch: f32,
    /// 视野放大系数，疾跑时略大于 1。
    pub fov_scale: f32,
}

/// 换坐标系以后的状态，见 [`Player::carry`]。
#[derive(Clone, Copy, Debug)]
pub struct Carried {
    pub pos: DVec3,
    /// 上一个物理步的位置，也换到新坐标里。
    pub previous: DVec3,
    pub vel: Vec3,
    pub look: Look,
}

/// 一帧的结果。世界修改以命令形式交给唯一写入者。
#[derive(Clone, Debug)]
pub struct FrameOutput {
    pub steps: u32,
    pub report: StepReport,
    pub camera: Camera,
    pub target: Option<Hit>,
    pub mining: MiningEvent,
    pub action: Option<UseAction>,
}

/// 按住右键期间锁存的动作类别，松开前不切换。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HoldMode {
    Use,
    Place,
}

pub struct Player {
    pub cfg: PlayerConfig,
    pub look: Look,
    pub body: Body,
    /// 自适应飞行与冲刺。宿主设 `enabled`、冲刺键和档位。
    pub cruise: Cruise,
    pub hotbar: Hotbar,
    clock: FixedClock,
    mining: Mining,
    place: RepeatTimer,
    use_latch: Option<HoldMode>,
    jump_tap: DoubleTap,
    sprint: Sprint,
    /// 乘坐中的座位：脚底位置与视点高度。有座位时不做身体物理。
    seat: Option<(DVec3, f32)>,
    prev_pos: DVec3,
    prev_eye: f32,
}

impl Player {
    pub fn new(pos: impl Into<DVec3>, cfg: PlayerConfig) -> Self {
        let body = Body::new(pos, &cfg);
        Self {
            clock: FixedClock::new(cfg.tick_hz, cfg.max_steps_per_frame),
            look: Look::default(),
            cruise: Cruise::default(),
            hotbar: Hotbar::default(),
            mining: Mining::default(),
            place: RepeatTimer::default(),
            use_latch: None,
            jump_tap: DoubleTap::default(),
            sprint: Sprint::default(),
            seat: None,
            prev_pos: body.pos,
            prev_eye: body.eye_height,
            body,
            cfg,
        }
    }

    /// 清空连按、疾跑锁定、连放计时、挖掘进度与右键锁存状态（用于失焦或打开面板时）。
    pub fn reset_input_state(&mut self) {
        self.jump_tap.reset();
        self.cruise.reset();
        self.sprint.reset();
        self.place.reset();
        self.use_latch = None;
        self.mining = Mining::default();
    }

    /// 把玩家直接放到 `feet`（脚底中心），清掉速度。相机不做插值，直接跳过去。
    pub fn teleport(&mut self, feet: impl Into<DVec3>) {
        let feet = feet.into();
        (self.body.pos, self.body.vel) = (feet, Vec3::ZERO);
        (self.body.apex_y, self.prev_pos) = (feet.y, feet);
        self.prev_eye = self.body.eye_height;
        self.cruise.reset();
        self.body.drive = Drive::default();
    }

    /// 把玩家挪到 `feet`，速度、下落起点和画面插值都跟着平移。用于纠正位置而不打断正在走的动作。
    pub fn shift(&mut self, feet: impl Into<DVec3>) {
        let feet = feet.into();
        let by = feet - self.body.pos;
        self.body.pos = feet;
        self.body.apex_y += by.y;
        self.prev_pos += by;
    }

    /// 上一个物理步的脚底位置。画面在它和当前位置之间插值。
    pub fn previous(&self) -> DVec3 {
        self.prev_pos
    }

    /// 换到另一套坐标里继续：位置、速度和视角一起换，插值、下落高度和按键状态接着算。
    pub fn carry(&mut self, to: Carried) {
        self.body.apex_y += to.pos.y - self.body.pos.y;
        self.body.pos = to.pos;
        self.body.vel = to.vel;
        self.prev_pos = to.previous;
        self.look = to.look;
    }

    /// 坐到载具上（脚底位置、视点高度）或离开。坐着时身体跟着座位走，不受重力和移动输入影响；
    /// 宿主每帧用新位置再设一次。
    pub fn set_seat(&mut self, seat: Option<(DVec3, f32)>) {
        self.seat = seat;
        if let Some((feet, eye)) = seat {
            self.body.eye_height = eye;
            self.teleport(feet);
            let b = &mut self.body;
            (b.on_ground, b.in_liquid, b.head_in_liquid) = (true, false, false);
            (b.in_lava, b.head_in_lava) = (false, false);
            (b.crouching, b.sprinting, b.flying, b.fov_boost) = (false, false, false, 0.0);
        }
    }

    pub fn camera(&self) -> Camera {
        let a = self.clock.alpha();
        let pos = self.prev_pos.lerp(self.body.pos, f64::from(a));
        let eye = self.prev_eye + (self.body.eye_height - self.prev_eye) * a;
        Camera {
            eye: pos + DVec3::Y * f64::from(eye),
            yaw: self.look.yaw,
            pitch: self.look.pitch,
            fov_scale: 1.0 + self.cfg.sprint_fov_boost * self.body.fov_boost,
        }
    }

    pub fn update<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        input: &FrameInput,
        frame_dt: f32,
    ) -> FrameOutput {
        self.look.apply(input.mouse_delta, &self.cfg);
        if let Some(slot) = input.slot_key {
            self.hotbar.select(slot);
        }
        self.hotbar.scroll(input.scroll);

        let mut movement = input.movement;
        let window = self.cfg.double_tap_window;
        if self.jump_tap.update(movement.jump, frame_dt, window) && self.body.can_fly {
            self.body.flying = !self.body.flying;
            self.body.vel.y = 0.0;
        }
        let horizontal = glam::Vec2::new(self.body.vel.x, self.body.vel.z);
        movement.sprint = self.sprint.update(
            &movement,
            input.sprint_pressed,
            horizontal,
            frame_dt,
            window,
        );

        self.drive_flight(v, &movement, frame_dt);

        let steps = self.clock.advance(frame_dt);
        let mut report = StepReport::default();
        for _ in 0..if self.seat.is_some() { 0 } else { steps } {
            self.prev_pos = self.body.pos;
            self.prev_eye = self.body.eye_height;
            report.merge(self.body.step_with_pitch(
                v,
                &self.cfg,
                self.look.yaw,
                self.look.pitch,
                &movement,
                self.clock.dt(),
            ));
        }

        let camera = self.camera();
        let target = raycast(v, camera.eye, self.look.direction(), self.cfg.reach);
        let attack = input.attack_held && !input.holds_weapon;
        let mining = self.mining.update(
            v,
            &self.cfg,
            target.as_ref(),
            attack,
            input.creative_break,
            input.held_tool,
            frame_dt,
        );
        let sneak = movement.sneak && !self.body.flying;
        let fire = self.place.tick(
            input.use_pressed,
            input.use_held,
            self.cfg.place_repeat_delay,
            frame_dt,
        );
        let body = (!input.block_passable).then(|| self.body.aabb(&self.cfg));
        let action = if !input.use_pressed && !input.use_held {
            self.use_latch = None;
            None
        } else if input.use_pressed {
            let candidate = target.and_then(|hit| {
                right_click(
                    v,
                    &hit,
                    // 飞行时 Shift 是下降键，不算潜行：右键可交互方块总是先打开界面。
                    sneak,
                    input.holds_block,
                    body.as_ref(),
                )
            });
            self.use_latch = match candidate {
                Some(UseAction::Use(_)) => Some(HoldMode::Use),
                Some(UseAction::Place(_)) => Some(HoldMode::Place),
                None if input.holds_block => Some(HoldMode::Place),
                None => None,
            };
            candidate
        } else if fire && self.use_latch == Some(HoldMode::Place) {
            target
                .and_then(|hit| right_click(v, &hit, sneak, input.holds_block, body.as_ref()))
                .filter(|a| matches!(a, UseAction::Place(_)))
        } else {
            None
        };
        FrameOutput {
            steps,
            report,
            camera,
            target,
            mining,
            action,
        }
    }

    /// 按本帧的周围情况决定飞行速度。冲刺键在允许飞行时顺带起飞。
    fn drive_flight<V: VoxelView + ?Sized>(&mut self, v: &V, m: &MoveInput, dt: f32) {
        if self.cruise.dashing() && self.body.can_fly {
            self.body.flying = true;
        }
        if !(self.body.flying && self.body.can_fly) {
            // 落地或停飞后从头加速；冲刺键状态留给宿主。
            let held = self.cruise.dashing();
            self.cruise.reset();
            self.cruise.set_dash(held);
            self.body.drive = Drive::default();
            return;
        }
        let (s, c) = self.look.yaw.sin_cos();
        let lift = f32::from(m.jump) - f32::from(m.sneak);
        let wish =
            Vec3::new(s, 0.0, -c) * m.forward + Vec3::new(c, 0.0, s) * m.right + Vec3::Y * lift;
        let base = if m.sprint && !m.sneak {
            self.cfg.fly_sprint_speed
        } else {
            self.cfg.fly_speed
        };
        let shape = Shape {
            feet: self.body.pos,
            radius: self.cfg.radius,
            height: self.cfg.height,
        };
        let intent = Intent {
            wish,
            look: self.look.direction(),
            base: base * self.cfg.speed_scale,
            sprint: m.sprint && !m.sneak,
        };
        self.body.drive = self.cruise.plan(v, &self.cfg.cruise, shape, intent, dt);
    }
}
