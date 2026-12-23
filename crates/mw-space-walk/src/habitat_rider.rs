//! `Rider` 与 `Nearby` 上的旋转居住舱辅助接口（约束、接触快照、外重力与单步物理入口）。
use crate::habitat_constraint::{HabitatContact, SurfaceConstraint};
use crate::habitat_walk::{step_ring_player, RingWalkContext};
use crate::rider::{Nearby, Rider};
use mw_physics::{frame_sample_for_placed, FrameSample};
use mw_player::{MoveInput, Player};
use mw_world::BlockRegistry;

impl Nearby<'_> {
    /// 构造该空间在 `time_ms` 时刻的随体参考系样本（外层重力与角加速度显式传入）。
    #[must_use]
    pub fn frame_sample(
        &self,
        time_ms: u64,
        gravity_outer: [f64; 3],
        spin_accel_outer: [f64; 3],
    ) -> FrameSample {
        frame_sample_for_placed(
            time_ms,
            &self.placed,
            gravity_outer,
            [0.0; 3],
            spin_accel_outer,
        )
    }
}

impl Rider {
    /// 设置或移除显式表面附着约束（如磁力靴或安全绳）。
    pub fn set_constraint(&mut self, constraint: Option<SurfaceConstraint>) {
        self.constraint = constraint;
    }

    /// 当前配置的显式表面附着约束。
    #[must_use]
    pub fn constraint(&self) -> Option<SurfaceConstraint> {
        self.constraint
    }

    /// 最近一次居住舱物理步的接触快照。
    #[must_use]
    pub fn contact(&self) -> HabitatContact {
        self.contact
    }

    /// 设置外层世界重力加速度（真空轨道站为 `[0.0; 3]`）。
    pub fn set_external_gravity(&mut self, gravity_outer: [f64; 3]) {
        self.external_gravity = gravity_outer;
    }

    /// 当前外层世界重力加速度。
    #[must_use]
    pub fn external_gravity(&self) -> [f64; 3] {
        self.external_gravity
    }

    /// 设置 `120 Hz` 固定物理子步余量（秒；非有限或负值归零）。
    pub fn set_substep_accum(&mut self, accum: f32) {
        self.substep_accum = if accum.is_finite() && accum >= 0.0 {
            accum
        } else {
            0.0
        };
    }

    /// 当前 `120 Hz` 固定物理子步余量（秒）。
    #[must_use]
    pub fn substep_accum(&self) -> f32 {
        self.substep_accum
    }

    /// 使用 `mw-physics` 随体系与库仑接触摩擦在大环内推进玩家（`120 Hz` 固定子步）。
    ///
    /// 与 `#2453` 站姿平滑完全分开；无支撑时不强制贴地、转向或刹停。
    pub fn step_ring_physics<R: BlockRegistry>(
        &mut self,
        player: &mut Player,
        near: &Nearby<'_>,
        sample: &FrameSample,
        input: &MoveInput,
        registry: &R,
        dt: f32,
    ) -> HabitatContact {
        self.step_ring_physics_with(player, near, sample, input, self.constraint, registry, dt)
    }

    /// 同 [`Self::step_ring_physics`]，但显式指定本步约束（例如维修环的磁力靴）。
    #[allow(clippy::too_many_arguments)]
    pub fn step_ring_physics_with<R: BlockRegistry>(
        &mut self,
        player: &mut Player,
        near: &Nearby<'_>,
        sample: &FrameSample,
        input: &MoveInput,
        constraint: Option<SurfaceConstraint>,
        registry: &R,
        dt: f32,
    ) -> HabitatContact {
        let physics = std::sync::Arc::clone(&player.cfg.physics);
        let view = near.view(registry).with_physics(&physics);
        let mut ctx = RingWalkContext {
            prev_placed: &self.here,
            placed: &near.placed,
            sample,
            constraint,
            external_gravity: self.external_gravity,
            accum: &mut self.substep_accum,
        };
        self.contact = step_ring_player(player, &view, &mut ctx, input, dt);
        self.here = near.placed;
        self.contact
    }
}
