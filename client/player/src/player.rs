//! 把时钟、视角、身体、射线、挖掘、放置和快捷栏组合成每帧一次的更新。

use crate::body::{Body, StepReport};
use crate::clock::FixedClock;
use crate::config::PlayerConfig;
use crate::hotbar::Hotbar;
use crate::input::FrameInput;
use crate::interact::{right_click, RepeatTimer, UseAction};
use crate::look::Look;
use crate::mining::{Mining, MiningEvent};
use crate::ray::{raycast, Hit};
use crate::taps::{DoubleTap, Sprint};
use crate::voxel::VoxelView;
use glam::Vec3;

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    /// 视野放大系数，疾跑时略大于 1。
    pub fov_scale: f32,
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

pub struct Player {
    pub cfg: PlayerConfig,
    pub look: Look,
    pub body: Body,
    pub hotbar: Hotbar,
    clock: FixedClock,
    mining: Mining,
    place: RepeatTimer,
    jump_tap: DoubleTap,
    sprint: Sprint,
    prev_pos: Vec3,
    prev_eye: f32,
}

impl Player {
    pub fn new(pos: Vec3, cfg: PlayerConfig) -> Self {
        let body = Body::new(pos, &cfg);
        Self {
            clock: FixedClock::new(cfg.tick_hz, cfg.max_steps_per_frame),
            look: Look::default(),
            hotbar: Hotbar::default(),
            mining: Mining::default(),
            place: RepeatTimer::default(),
            jump_tap: DoubleTap::default(),
            sprint: Sprint::default(),
            prev_pos: pos,
            prev_eye: body.eye_height,
            body,
            cfg,
        }
    }

    /// 把玩家直接放到 `feet`（脚底中心），清掉速度。相机不做插值，直接跳过去。
    pub fn teleport(&mut self, feet: Vec3) {
        self.body.pos = feet;
        self.body.vel = Vec3::ZERO;
        self.body.apex_y = feet.y;
        self.prev_pos = feet;
        self.prev_eye = self.body.eye_height;
    }

    pub fn camera(&self) -> Camera {
        let a = self.clock.alpha();
        let pos = self.prev_pos.lerp(self.body.pos, a);
        let eye = self.prev_eye + (self.body.eye_height - self.prev_eye) * a;
        Camera {
            eye: pos + Vec3::Y * eye,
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

        let steps = self.clock.advance(frame_dt);
        let mut report = StepReport::default();
        for _ in 0..steps {
            self.prev_pos = self.body.pos;
            self.prev_eye = self.body.eye_height;
            report.merge(
                self.body
                    .step(v, &self.cfg, self.look.yaw, &movement, self.clock.dt()),
            );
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
            frame_dt,
        );
        let fire = self.place.tick(
            input.use_pressed,
            input.use_held,
            self.cfg.place_repeat_delay,
            frame_dt,
        );
        let action = match (fire, target) {
            (true, Some(hit)) => right_click(
                v,
                &hit,
                // 飞行时 Shift 是下降键，不算潜行：右键可交互方块总是先打开界面。
                movement.sneak && !self.body.flying,
                input.holds_block,
                &self.body.aabb(&self.cfg),
            ),
            _ => None,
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
}
