//! 掉落物的一步物理：复用 `mw-physics` 重力场、参考系动力学与库仑接触摩擦求解。
//!
//! 水流与浮力作为显式介质作用处理；真空/运动参考系下不叠加旧版 `1 - ground_friction*dt`
//! 线性衰减。沿轴分段扫掠避免高速穿越 1 格厚舱壁。

use crate::drops::ItemDrop;
use crate::env::{DropEnv, DEFAULT_SURFACE_MATERIAL, DEFAULT_SURFACE_MATERIAL_ID};
use mw_coord::Coord;
use mw_physics::contact::{
    normal_load_from_accel, resolve_material_pair, solve_contact, ContactInput,
};
use mw_physics::{MaterialDef, MaterialId};

/// 掉落物半径（格）。
pub const RADIUS: f32 = 0.125;

/// 贴面接触探测距离（格）。
const CONTACT_PROBE: f32 = 1e-3;

/// 正向贴面防嵌入微小退让（格）。
const FACE_EPS: f32 = 1e-4;

/// 扫掠碰撞单步最大移动距离（格），小于 1 格以防穿墙。
const MAX_SWEEP_STEP: f32 = 0.25;

/// 掉落物脚下的世界（只读采样）。`cell` 是整数格坐标。
pub trait Field {
    /// 该格是否实心，会挡住掉落物。
    fn solid(&self, cell: [Coord; 3]) -> bool;
    /// 该格是否有水（任何液体）。
    fn wet(&self, cell: [Coord; 3]) -> bool;
    /// 该格水平水流（x、z 方向，格每秒）；静水为零。
    fn flow(&self, cell: [Coord; 3]) -> [f32; 2];
    /// 该格表面稳定材质标识；未覆盖时返回 `"base:plain"`。
    fn material_id(&self, _cell: [Coord; 3]) -> MaterialId {
        MaterialId(DEFAULT_SURFACE_MATERIAL_ID.to_owned())
    }
    /// 该格表面物理材质参数；未覆盖时返回默认普通地面材质。
    fn material(&self, _cell: [Coord; 3]) -> MaterialDef {
        DEFAULT_SURFACE_MATERIAL
    }
}

fn cell_of(p: [f32; 3]) -> [Coord; 3] {
    [
        p[0].floor() as Coord,
        p[1].floor() as Coord,
        p[2].floor() as Coord,
    ]
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

struct FaceContact {
    normal: [f64; 3],
    load: f32,
    effective: MaterialDef,
    mat_id: MaterialId,
}

/// 在给定环境中推进一个掉落物 `dt` 秒。
pub(crate) fn step_with_env(
    d: &mut ItemDrop,
    dt: f32,
    field: &dyn Field,
    env: &DropEnv,
    float_speed: f32,
) {
    if !dt.is_finite() || dt <= 0.0 {
        return;
    }
    let here = cell_of(d.pos);
    if env.allow_medium && field.wet(here) {
        let f = field.flow(here);
        let rate = (3.0 * dt).min(1.0);
        d.vel[0] += (f[0] - d.vel[0]) * rate;
        d.vel[2] += (f[1] - d.vel[2]) * rate;
        // 水里由显式浮力与水阻缓慢上浮。
        d.vel[1] += (float_speed - d.vel[1]) * rate;
        move_swept(d, dt, field, 0.0);
        return;
    }

    let r_local = [
        f64::from(d.pos[0]),
        f64::from(d.pos[1]),
        f64::from(d.pos[2]),
    ];
    let v_rel = [
        f64::from(d.vel[0]),
        f64::from(d.vel[1]),
        f64::from(d.vel[2]),
    ];
    let dt64 = f64::from(dt);
    let accel = crate::ring_accel::accel_in(env, r_local, v_rel, dt64);
    let accel_f32 = [accel[0] as f32, accel[1] as f32, accel[2] as f32];
    let mass = env.mass.max(f32::EPSILON);

    let contacts = find_compressed_contacts(d.pos, v_rel, accel_f32, mass, field, env);
    let mut new_vel = v_rel;
    let mut bounce = 0.0f32;

    if contacts.is_empty() {
        for (v, a) in new_vel.iter_mut().zip(accel) {
            *v += a * dt64;
        }
        if env.frame.is_stationary() {
            if let Some(term) = env.terminal_speed {
                new_vel[1] = new_vel[1].max(-f64::from(term));
            }
        }
    } else {
        // 先去除各受压接触法向的侵入加速度分量，再经库仑圆锥结算切向摩擦冲量。
        let mut constrained = accel;
        for c in &contacts {
            bounce = bounce.max(c.effective.restitution);
            let vn = dot3(new_vel, c.normal);
            if vn < 0.0 {
                for (v, n) in new_vel.iter_mut().zip(c.normal) {
                    *v -= n * vn;
                }
            }
            let an = dot3(constrained, c.normal);
            if an < 0.0 {
                for (a, n) in constrained.iter_mut().zip(c.normal) {
                    *a -= n * an;
                }
            }
        }

        let mut j_fric_total = [0.0f64; 3];
        for c in &contacts {
            let an = dot3(accel, c.normal);
            let a_t = [
                accel[0] - c.normal[0] * an,
                accel[1] - c.normal[1] * an,
                accel[2] - c.normal[2] * an,
            ];
            let ext_j = [
                (f64::from(mass) * a_t[0] * dt64) as f32,
                (f64::from(mass) * a_t[1] * dt64) as f32,
                (f64::from(mass) * a_t[2] * dt64) as f32,
            ];
            let input = ContactInput {
                contacting: true,
                mass,
                dt,
                normal_local: [c.normal[0] as f32, c.normal[1] as f32, c.normal[2] as f32],
                normal_load: c.load,
                rel_vel_local: [new_vel[0] as f32, new_vel[1] as f32, new_vel[2] as f32],
                external_tangent_impulse: ext_j,
                material_a: env.drop_material_id.clone(),
                material_b: c.mat_id.clone(),
                effective: c.effective,
            };
            if let Ok(res) = solve_contact(&input) {
                // 保持受压法向无额外切向漂移，把摩擦冲量折算为速度变化。
                j_fric_total[0] += f64::from(res.friction_impulse[0]);
                j_fric_total[1] += f64::from(res.friction_impulse[1]);
                j_fric_total[2] += f64::from(res.friction_impulse[2]);
            }
        }

        let inv_m = 1.0 / f64::from(mass);
        for ((v, a), jf) in new_vel.iter_mut().zip(constrained).zip(j_fric_total) {
            *v += a * dt64 + jf * inv_m;
        }
        // 多面同时受压时再清掉任何由摩擦累加产生的法向微分量。
        for c in &contacts {
            let vn = dot3(new_vel, c.normal);
            if vn < 0.0 {
                for (v, n) in new_vel.iter_mut().zip(c.normal) {
                    *v -= n * vn;
                }
            }
        }
    }

    d.vel = [new_vel[0] as f32, new_vel[1] as f32, new_vel[2] as f32];
    move_swept(d, dt, field, bounce);
}

fn find_compressed_contacts(
    pos: [f32; 3],
    v_rel: [f64; 3],
    accel: [f32; 3],
    mass: f32,
    field: &dyn Field,
    env: &DropEnv,
) -> Vec<FaceContact> {
    let mut out = Vec::new();
    let corner = RADIUS - FACE_EPS;
    for axis in 0..3 {
        let a1 = (axis + 1) % 3;
        let a2 = (axis + 2) % 3;
        for sign in [-1.0f32, 1.0f32] {
            let mut normal = [0.0f64; 3];
            normal[axis] = -f64::from(sign);
            // 正在远离支撑面时不构成受压接触。
            if dot3(v_rel, normal) > 1e-5 {
                continue;
            }
            let normal_f32 = [normal[0] as f32, normal[1] as f32, normal[2] as f32];
            let load = normal_load_from_accel(mass, accel, normal_f32).unwrap_or(0.0);
            if load <= 0.0 {
                continue;
            }
            let mut probe = pos;
            probe[axis] += sign * (RADIUS + CONTACT_PROBE);
            let mut hit = None;
            for o1 in [-corner, corner] {
                for o2 in [-corner, corner] {
                    let mut p = probe;
                    p[a1] += o1;
                    p[a2] += o2;
                    let cell = cell_of(p);
                    if field.solid(cell) {
                        hit = Some(cell);
                        break;
                    }
                }
                if hit.is_some() {
                    break;
                }
            }
            if let Some(cell) = hit {
                let mat_id = field.material_id(cell);
                let mat_def = field.material(cell);
                let effective = resolve_material_pair(
                    &env.drop_material_id,
                    env.drop_material,
                    &mat_id,
                    mat_def,
                    &env.overrides,
                )
                .unwrap_or(mat_def);
                out.push(FaceContact {
                    normal,
                    load,
                    effective,
                    mat_id,
                });
            }
        }
    }
    out
}

/// 沿三个坐标轴分段扫掠移动，碰撞后精确贴齐方块面并防止高速穿墙。
fn move_swept(d: &mut ItemDrop, dt: f32, field: &dyn Field, restitution: f32) {
    for axis in 0..3 {
        let delta = d.vel[axis] * dt;
        if delta == 0.0 {
            continue;
        }
        let steps = (delta.abs() / MAX_SWEEP_STEP).ceil().max(1.0) as u32;
        let part = delta / steps as f32;
        for _ in 0..steps {
            let mut next = d.pos;
            next[axis] += part;
            if let Some(hit) = blocking_coord(field, next, axis, part.signum()) {
                d.pos[axis] = if part < 0.0 {
                    (hit + 1) as f32 + RADIUS
                } else {
                    hit as f32 - RADIUS - FACE_EPS
                };
                d.vel[axis] = if restitution > 0.0 {
                    -d.vel[axis] * restitution
                } else {
                    0.0
                };
                break;
            }
            d.pos = next;
        }
    }
}

/// 若小立方体放在 `at` 嵌进实心格，返回沿 `axis` 前进方向 `dir` 命中的格坐标。
fn blocking_coord(field: &dyn Field, at: [f32; 3], axis: usize, dir: f32) -> Option<Coord> {
    let mut best: Option<Coord> = None;
    for dx in [-RADIUS, RADIUS] {
        for dy in [-RADIUS, RADIUS] {
            for dz in [-RADIUS, RADIUS] {
                let cell = cell_of([at[0] + dx, at[1] + dy, at[2] + dz]);
                if field.solid(cell) {
                    let c = cell[axis];
                    best = Some(match best {
                        None => c,
                        Some(prev) if dir < 0.0 => prev.max(c),
                        Some(prev) => prev.min(c),
                    });
                }
            }
        }
    }
    best
}
