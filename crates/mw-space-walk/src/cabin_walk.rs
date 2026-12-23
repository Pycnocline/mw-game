//! 直格舱内的玩家步进：固定 120 Hz 物理子步、真实体素碰撞与库仑接触摩擦。
//!
//! 复用 `mw-physics` 的随体系加速度与无状态库仑接触求解器，保留舱内方块的真实碰撞高度、
//! 材质查表、潜行防坠与低台阶上跳；坐席锁定由宿主在调用前排除。
use crate::cabin_probe::{
    deck_cell, load_from_accel, probe_contact, resolve_surface, toward_2d, toward_f, DECK_NORMAL,
};
use crate::convert::d3;
use crate::rider::{Nearby, Rider};
use glam::{Vec2, Vec3};
use mw_physics::contact::{solve_contact, ContactInput};
use mw_physics::{
    frame_accel, ContactResult, FrameSample, MaterialId, MaterialPairOverride, FIXED_DT,
};
use mw_player::collide::{any_solid, supported, sweep, Aabb};
use mw_player::movement::move_horizontal;
use mw_player::{Carried, MoveInput, Player, VoxelView};
use mw_world::BlockRegistry;

/// 单帧内最多允许补跑的固定物理子步数，防止卡顿引发螺旋。
const MAX_SUBSTEPS: u32 = 12;
/// 静摩擦系数低于此值视为滑面（冰），主动蹬地不放大抓力。
const SLIPPERY_BELOW: f32 = 0.5;

impl Rider {
    /// 使用 `mw-physics` 随体系与库仑接触摩擦在直格舱内推进玩家（`120 Hz` 固定子步）。
    ///
    /// 调用方须传入由实际物理步生成的 [`FrameSample`]（严禁使用渲染插值量 `shown`）。
    pub fn step_cabin_physics<R: BlockRegistry>(
        &mut self,
        player: &mut Player,
        near: &Nearby<'_>,
        sample: &FrameSample,
        input: &MoveInput,
        registry: &R,
        dt: f32,
    ) -> Option<ContactResult> {
        let physics = std::sync::Arc::clone(&player.cfg.physics);
        let view = near.view(registry).with_physics(&physics);
        step_cabin_player(player, &view, sample, input, &mut self.substep_accum, dt)
    }
}

/// 在直格舱体素视图上按 `120 Hz` 固定物理子步推进未固定玩家。
///
/// 返回最后一个物理子步的接触求解结果；输入非法时不产生额外冲量。
pub fn step_cabin_player(
    player: &mut Player,
    view: &dyn VoxelView,
    sample: &FrameSample,
    input: &MoveInput,
    accum: &mut f32,
    dt: f32,
) -> Option<ContactResult> {
    step_cabin_player_with_overrides(player, view, sample, &[], input, accum, dt)
}

/// 同 [`step_cabin_player`]，额外支持显式材质配对覆盖表（用于扩展材质或验收基准）。
pub fn step_cabin_player_with_overrides(
    player: &mut Player,
    view: &dyn VoxelView,
    sample: &FrameSample,
    overrides: &[MaterialPairOverride],
    input: &MoveInput,
    accum: &mut f32,
    dt: f32,
) -> Option<ContactResult> {
    if !dt.is_finite() || dt <= 0.0 || sample.validate().is_err() {
        return player.body.contact.clone();
    }
    if !accum.is_finite() || *accum < 0.0 {
        *accum = 0.0;
    }
    let dt_sub = FIXED_DT as f32;
    *accum += dt;
    let mut steps = 0;
    let mut last = None;
    while *accum + 1e-6 >= dt_sub && steps < MAX_SUBSTEPS {
        *accum = (*accum - dt_sub).max(0.0);
        steps += 1;
        let prev = player.body.pos;
        last = substep(player, view, sample, overrides, input, dt_sub);
        player.carry(Carried {
            pos: player.body.pos,
            previous: prev,
            vel: player.body.vel,
            look: player.look,
        });
    }
    if steps == 0 {
        return probe_contact(player, view, sample, overrides);
    }
    last
}

fn substep(
    player: &mut Player,
    view: &dyn VoxelView,
    sample: &FrameSample,
    overrides: &[MaterialPairOverride],
    input: &MoveInput,
    dt: f32,
) -> Option<ContactResult> {
    let cfg = &player.cfg;
    if input.sneak {
        player.body.crouching = true;
    } else if player.body.crouching
        && !any_solid(
            view,
            &Aabb::from_feet(player.body.pos, cfg.radius, cfg.height),
        )
    {
        player.body.crouching = false;
    }

    let was_ground = player.body.on_ground;
    let aabb = player.body.aabb(cfg);
    let touching = supported(view, &aabb, 0.005);
    let under = deck_cell(view, &aabb);
    let mat_b = view.material(under);
    let effective = resolve_surface(player, &mat_b, overrides);
    let speed_scale = cfg.surface(view.surface(under)).speed;

    let (s, co) = player.look.yaw.sin_cos();
    let raw = Vec3::new(s, 0.0, -co) * input.forward + Vec3::new(co, 0.0, s) * input.right;
    let amount = raw.length().min(1.0);
    let wish_dir = Vec2::new(raw.x, raw.z).normalize_or_zero();
    let moving = amount > 1e-3;
    player.body.sprinting = input.sprint && input.forward > 0.1 && !player.body.crouching;
    let max_speed = match (player.body.crouching, player.body.sprinting) {
        (true, _) => cfg.crouch_speed,
        (_, true) => cfg.sprint_speed,
        _ => cfg.walk_speed,
    } * amount
        * cfg.speed_scale
        * cfg.gear_scale
        * speed_scale;

    let pos_d = player.body.pos.to_array();
    let vel_d = d3(player.body.vel);
    let a_frame = frame_accel(sample, pos_d, vel_d);
    let pressing = touching && vel_d[1] <= 1e-6;
    let normal_load = if pressing {
        load_from_accel(a_frame)
    } else {
        0.0
    };
    let supported_now = pressing && normal_load > 0.0;
    let dt_f64 = f64::from(dt);
    let ext_t = [
        (a_frame[0] * dt_f64) as f32,
        0.0,
        (a_frame[2] * dt_f64) as f32,
    ];
    let cur_t = Vec2::new(player.body.vel.x, player.body.vel.z);
    let mut eff = effective;
    // 主动蹬地加速时按材质抓地倍率放大；站立不动时保留精确库仑阈值，滑面不放大。
    let speeding_up = moving && cur_t.length() <= max_speed + 0.1;
    if supported_now && speeding_up && eff.static_friction >= SLIPPERY_BELOW {
        eff.static_friction *= cfg.drive_grip;
        eff.kinetic_friction *= cfg.drive_grip;
    }
    let rel_v = if supported_now && moving {
        let want_t = toward_2d(cur_t, wish_dir * max_speed, cfg.ground_accel * dt);
        [
            player.body.vel.x - want_t.x,
            0.0,
            player.body.vel.z - want_t.y,
        ]
    } else {
        [player.body.vel.x, 0.0, player.body.vel.z]
    };
    let res = solve_contact(&ContactInput {
        contacting: supported_now,
        mass: 1.0,
        dt,
        normal_local: DECK_NORMAL,
        normal_load,
        rel_vel_local: rel_v,
        external_tangent_impulse: ext_t,
        material_a: MaterialId("base:player".to_owned()),
        material_b: mat_b,
        effective: eff,
    })
    .ok();

    let mut next_vel = if supported_now {
        let fric = res.as_ref().map_or([0.0; 3], |r| r.friction_impulse);
        Vec3::new(
            (vel_d[0] + a_frame[0] * dt_f64 + f64::from(fric[0])) as f32,
            0.0,
            (vel_d[2] + a_frame[2] * dt_f64 + f64::from(fric[2])) as f32,
        )
    } else {
        Vec3::new(
            (vel_d[0] + a_frame[0] * dt_f64) as f32,
            (vel_d[1] + a_frame[1] * dt_f64) as f32,
            (vel_d[2] + a_frame[2] * dt_f64) as f32,
        )
    };

    let can_jump = (was_ground || supported_now) && player.body.vel.y <= 0.1 && normal_load > 0.0;
    if can_jump && input.jump {
        next_vel.y = cfg.jump_speed;
    }

    let dy = next_vel.y * dt;
    let ay = sweep(view, &player.body.aabb(cfg), 1, f64::from(dy));
    player.body.pos.y += ay;
    if (ay - f64::from(dy)).abs() > 1e-6 {
        next_vel.y = 0.0;
    }

    let h = if player.body.crouching {
        cfg.crouch_height
    } else {
        cfg.height
    };
    let guard = player.body.crouching && was_ground && supported_now;
    let can_step = (was_ground || supported_now) && next_vel.y <= 0.0;
    let (slide, _) = move_horizontal(
        view,
        cfg,
        player.body.pos,
        h,
        Vec2::new(next_vel.x, next_vel.z) * dt,
        guard,
        can_step,
    );
    player.body.pos = slide.pos;
    if slide.blocked[0] {
        next_vel.x = 0.0;
    }
    if slide.blocked[1] {
        next_vel.z = 0.0;
    }
    player.body.vel = next_vel;

    let now_touching = supported(view, &player.body.aabb(cfg), 0.005);
    let now_load = load_from_accel(frame_accel(
        sample,
        player.body.pos.to_array(),
        d3(player.body.vel),
    ));
    let now_supported = now_touching && now_load > 0.0 && player.body.vel.y <= 0.0;
    player.body.on_ground = now_supported;
    player.body.contact = if now_supported { res.clone() } else { None };
    let eye = if player.body.crouching {
        cfg.crouch_eye_height
    } else {
        cfg.eye_height
    };
    player.body.eye_height = toward_f(player.body.eye_height, eye, cfg.eye_speed * dt);
    let fov = if player.body.sprinting && moving {
        1.0
    } else {
        0.0
    };
    player.body.fov_boost = toward_f(player.body.fov_boost, fov, cfg.fov_rate * dt);
    res
}
