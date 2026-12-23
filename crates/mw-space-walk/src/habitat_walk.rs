//! 大环上的玩家步进：固定 120 Hz 物理子步、体素碰撞、跨越首尾接缝与失重脱离。
//!
//! 接触求解与 `#2453` 的站姿平滑完全分离：这里只更新玩家的物理位置、速度、支撑与接触结果，
//! 不修改站姿平滑器。无支撑时不强制贴地、转向或刹停。
use crate::convert::{d3, f3, p3};
use crate::habitat::{resolve_player_surface, step_ring_point, zone_at, SurfaceContactInput};
use crate::habitat_constraint::{ConstraintKind, HabitatContact, SurfaceConstraint};
use crate::habitat_pose::{floor_gap, lerp_placed, probe_contact};
use glam::{DVec3, Vec2, Vec3};
use mw_physics::{FrameSample, MaterialId, FIXED_DT};
use mw_player::collide::{any_solid, supported, sweep, Aabb};
use mw_player::{Carried, MoveInput, Player, VoxelView};
use mw_space::{Mover, Placed};

/// 单帧内最多允许补跑的固定物理子步数，防止卡顿引发螺旋。
const MAX_SUBSTEPS: u32 = 12;

/// 环上玩家一步的综合输入与选项。
pub(crate) struct RingWalkContext<'a> {
    pub prev_placed: &'a Placed,
    pub placed: &'a Placed,
    pub sample: &'a FrameSample,
    pub constraint: Option<SurfaceConstraint>,
    pub external_gravity: [f64; 3],
    pub accum: &'a mut f32,
}

/// 在大环参考系中推进玩家 `dt` 秒，使用 `120 Hz` 固定物理子步。
///
/// 返回最后一个物理子步的 [`HabitatContact`]。
pub(crate) fn step_ring_player(
    player: &mut Player,
    view: &dyn VoxelView,
    ctx: &mut RingWalkContext<'_>,
    input: &MoveInput,
    dt: f32,
) -> HabitatContact {
    let dt_sub = FIXED_DT as f32;
    *ctx.accum += dt.max(0.0);
    let planned = (((*ctx.accum + 1e-6) / dt_sub).floor() as u32).min(MAX_SUBSTEPS);
    let mut steps = 0;
    let mut prev_placed = *ctx.prev_placed;
    let mut last_contact = HabitatContact {
        in_volume: true,
        ..HabitatContact::default()
    };
    while *ctx.accum + 1e-6 >= dt_sub && steps < MAX_SUBSTEPS {
        *ctx.accum = (*ctx.accum - dt_sub).max(0.0);
        steps += 1;
        let frac = if planned > 0 {
            f64::from(steps) / f64::from(planned)
        } else {
            1.0
        };
        let cur_placed = lerp_placed(ctx.prev_placed, ctx.placed, frac);
        let prev = player.body.pos;
        last_contact = substep(
            player,
            view,
            &prev_placed,
            &cur_placed,
            ctx.sample,
            ctx.constraint,
            ctx.external_gravity,
            input,
            dt_sub,
        );
        prev_placed = cur_placed;
        let prev_wrapped = p3(cur_placed
            .grid
            .near(prev.to_array(), player.body.pos.to_array()));
        player.carry(Carried {
            pos: player.body.pos,
            previous: prev_wrapped,
            vel: player.body.vel,
            look: player.look,
        });
    }
    if steps == 0 {
        last_contact = probe_contact(player, view, ctx.placed, ctx.sample, ctx.constraint);
    }
    last_contact
}

#[allow(clippy::too_many_arguments)]
fn substep(
    player: &mut Player,
    view: &dyn VoxelView,
    prev_placed: &Placed,
    placed: &Placed,
    sample: &FrameSample,
    constraint: Option<SurfaceConstraint>,
    external_gravity: [f64; 3],
    input: &MoveInput,
    dt: f32,
) -> HabitatContact {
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

    let touching = supported(view, &player.body.aabb(cfg), 0.005);
    let under = (player.body.pos - DVec3::Y * 0.05).floor().as_ivec3();
    let mat_b = view.material(under);
    let effective = resolve_player_surface(cfg, &mat_b);
    let speed_scale = cfg.surface(view.surface(under)).speed;
    let zone = zone_at(&placed.grid, player.body.pos.to_array());
    let probe = constraint.map_or(1.0, |c| c.reach.max(1.0));
    let gap = if touching {
        0.0
    } else {
        floor_gap(view, player.body.pos, probe)
    };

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

    let wish_vel_local = if moving && touching {
        let cur_t = Vec2::new(player.body.vel.x, player.body.vel.z);
        let want_t = toward_2d(cur_t, wish_dir * max_speed, cfg.ground_accel * dt);
        let axes = placed.grid.axes(player.body.pos.to_array());
        let world_t =
            [0, 1, 2].map(|c| axes[0][c] * f64::from(want_t.x) + axes[2][c] * f64::from(want_t.y));
        Some(world_t)
    } else {
        None
    };

    let can_jump = player.body.on_ground && player.body.vel.y <= 0.1;
    let jumping = can_jump && input.jump;
    let c_input = SurfaceContactInput {
        mass: 1.0,
        feet_touching: touching,
        gap,
        zone,
        material_a: MaterialId("base:player".to_owned()),
        material_b: mat_b,
        effective,
        constraint,
        wish_vel_local,
    };
    let before = player.body.pos.to_array();
    let mut mover = Mover {
        at: before,
        velocity: d3(player.body.vel),
    };
    let active_constraint = constraint.filter(|c| {
        if c.kind != ConstraintKind::MagBoots || touching {
            return true;
        }
        // 在外部重力已将人压回表面（如环顶朝上甲板）时，离地后不再额外磁吸下拉，按真实重力抛物落回。
        let up_local = placed.grid.axes(before)[1];
        let g = sample.gravity_local;
        let g_mag = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt();
        let g_dot_up = crate::habitat::dot(g, up_local);
        !(g_mag > 1e-6 && g_dot_up < -0.5 * g_mag)
    });
    let active_pull = active_constraint.map_or(0.0, |c| c.effective_pull(gap));
    let mut contact = if !touching && active_pull <= 0.0 && !jumping {
        // 空中/失重无约束态直接在外层惯性系推进：大环中途加速、急停或反转绝不隔空拖曳。
        let mut outer = prev_placed.leave(mover);
        for (axis, g) in external_gravity.iter().enumerate() {
            outer.velocity[axis] += g * f64::from(dt);
            outer.at[axis] += outer.velocity[axis] * f64::from(dt);
        }
        mover = placed.enter(outer);
        player.body.contact = None;
        HabitatContact {
            in_volume: true,
            force_source: Some(crate::habitat_constraint::ForceSource::Unsupported),
            ..HabitatContact::default()
        }
    } else {
        let (mut contact, result) =
            step_ring_point(placed, sample, &mut mover, &c_input, f64::from(dt));
        if jumping {
            // 先完成本步地面蹬地摩擦，再施加起跳速度（与 mw-player::Body::step 次序一致）。
            mover.velocity[1] = f64::from(cfg.jump_speed);
            mover.at[1] = before[1] + mover.velocity[1] * f64::from(dt);
            contact.feet_touching = false;
            contact.normal_load_per_mass = 0.0;
        }
        player.body.contact = contact.is_supported().then_some(result);
        contact
    };
    let delta = d3_sub(placed.grid.near(mover.at, before), before);
    let mut next_pos = player.body.pos;
    let mut next_vel = f3(mover.velocity);
    let mut blocked = [false; 3];
    for axis in [1, 0, 2] {
        let mut box_now = player.body.aabb(cfg);
        let shift = next_pos - player.body.pos;
        box_now.min += shift;
        box_now.max += shift;
        let moved = sweep(view, &box_now, axis, delta[axis]);
        next_pos[axis] += moved;
        if (moved - delta[axis]).abs() > 1e-6 {
            blocked[axis] = true;
            next_vel[axis] = 0.0;
        }
    }
    if blocked[1] && delta[1] < 0.0 {
        contact.feet_touching = true;
    }
    player.body.pos = next_pos;
    player.body.vel = next_vel;
    let now_touching = supported(view, &player.body.aabb(cfg), 0.005);
    contact.feet_touching = now_touching;
    player.body.on_ground = contact.is_supported();
    if !player.body.on_ground {
        player.body.contact = None;
    }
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

    // 跨首尾接缝时收回一圈以内，保持速度与接触连续。
    let wrapped = placed.grid.unwind(player.body.pos.to_array());
    if wrapped != player.body.pos.to_array() {
        player.body.pos = p3(wrapped);
    }
    contact
}

fn toward_2d(cur: Vec2, target: Vec2, max: f32) -> Vec2 {
    let d = target - cur;
    let len = d.length();
    if len <= max {
        target
    } else {
        cur + d / len * max
    }
}

fn toward_f(cur: f32, target: f32, max: f32) -> f32 {
    cur + (target - cur).clamp(-max, max)
}

fn d3_sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
