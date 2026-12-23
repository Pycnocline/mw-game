//! 水平惯性：这一步结束时身体带着多快的水平速度。
//!
//! 地面接触通过 [`mw_physics::contact::solve_contact`] 统一受库仑静/动摩擦锥约束，
//! 不再叠加旧的地面刹车倍率；空气阻力、游泳和攀爬保持独立路径。

use crate::body::toward;
use crate::config::PlayerConfig;
use glam::{Vec2, Vec3};
use mw_physics::contact::{
    normal_load_from_accel, resolve_material_pair, solve_contact, ContactInput,
};
use mw_physics::{ContactResult, MaterialId};

/// 静摩擦系数低于它算滑的地面（冰），蹬地不加抓力。
const SLIPPERY_BELOW: f32 = 0.5;

/// 身体此刻靠什么改变速度。
#[derive(Clone, Debug)]
pub(crate) enum Footing {
    /// 在液体里，带着水流的速度及当前介质的加减速。
    Liquid {
        current: Vec2,
        accel: f32,
        friction: f32,
    },
    /// 站在地上，经库仑接触与摩擦求解。
    Ground {
        material: MaterialId,
        speed_scale: f32,
        normal: Vec3,
        down: Vec3,
        gravity: f32,
    },
    /// 抓着梯子。
    Ladder,
    /// 悬空。
    Air,
}

pub(crate) struct Walk {
    /// 上一步的水平速度。
    pub vel: Vec2,
    /// 想走的方向（单位向量或零）。
    pub wish: Vec2,
    /// 想走多快。
    pub speed: f32,
}

pub(crate) fn horizontal(
    c: &PlayerConfig,
    w: Walk,
    on: Footing,
    dt: f32,
) -> (Vec2, Option<ContactResult>) {
    let moving = w.speed > 1e-3 && w.wish != Vec2::ZERO;
    let target = if moving { w.wish * w.speed } else { Vec2::ZERO };
    // 比想走的还快（松手、疾跑转步行、被炸飞落地）时靠阻力减速，否则靠自己蹬。
    let slowing = !moving || w.vel.length() > target.length() + 0.1;
    match on {
        Footing::Liquid {
            current,
            accel,
            friction,
        } => {
            let rate = if moving { accel } else { friction };
            (toward(w.vel, target + current, rate * dt), None)
        }
        Footing::Ground {
            material,
            speed_scale,
            normal,
            down,
            gravity,
        } => solve_ground(
            c,
            w,
            moving,
            material,
            speed_scale,
            normal,
            down,
            gravity,
            dt,
        ),
        Footing::Ladder => {
            let rate = if slowing {
                c.ground_friction
            } else {
                c.ground_accel
            };
            (toward(w.vel, target, rate * dt), None)
        }
        Footing::Air => {
            // 起跳时多快就保持多快，方向键只能小幅修正，不能越修越快。
            if !moving {
                return (toward(w.vel, Vec2::ZERO, c.air_drag * dt), None);
            }
            let cap = w.vel.length().max(w.speed);
            let next = w.vel + w.wish * (c.air_accel * dt);
            (next.clamp_length_max(cap), None)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn solve_ground(
    c: &PlayerConfig,
    w: Walk,
    moving: bool,
    material: MaterialId,
    speed_scale: f32,
    normal: Vec3,
    down: Vec3,
    gravity: f32,
    dt: f32,
) -> (Vec2, Option<ContactResult>) {
    let g_vec = down * gravity;
    let normal_load =
        normal_load_from_accel(1.0, g_vec.to_array(), normal.to_array()).unwrap_or(0.0);
    let player_id = MaterialId("base:player".to_owned());
    let ground_def = c.surface_material(&material);
    let overrides = c.material_overrides();
    let mut effective = resolve_material_pair(
        &player_id,
        c.player_material,
        &material,
        ground_def,
        &overrides,
    )
    .unwrap_or(ground_def);
    // 自己蹬着加速时脚抓得更牢，起步才干脆；滑的地面和减速照旧。
    let speeding_up = moving && w.vel.length() <= w.speed * speed_scale + 0.1;
    if speeding_up && effective.static_friction >= SLIPPERY_BELOW {
        effective.static_friction *= c.drive_grip;
        effective.kinetic_friction *= c.drive_grip;
    }

    // 重力在接触切平面上的外部冲量。
    let g_t = g_vec - normal * g_vec.dot(normal);
    let ext_t = g_t * dt;

    // 主动行走意图先受腿部最大加速度限制；松手制动时无额外倍率，直接受抓地摩擦锥限制。
    let want = if moving {
        let cap = w.wish * (w.speed * speed_scale);
        toward(w.vel, cap, c.ground_accel * dt)
    } else {
        Vec2::ZERO
    };
    let rel_v = Vec3::new(w.vel.x - want.x, 0.0, w.vel.y - want.y);
    let input = ContactInput {
        contacting: true,
        mass: 1.0,
        dt,
        normal_local: normal.to_array(),
        normal_load,
        rel_vel_local: rel_v.to_array(),
        external_tangent_impulse: ext_t.to_array(),
        material_a: player_id,
        material_b: material,
        effective,
    };
    let Ok(res) = solve_contact(&input) else {
        return (w.vel + Vec2::new(ext_t.x, ext_t.z), None);
    };
    let fric = Vec3::from(res.friction_impulse);
    let next = Vec2::new(w.vel.x + ext_t.x + fric.x, w.vel.y + ext_t.z + fric.z);
    (next, Some(res))
}
