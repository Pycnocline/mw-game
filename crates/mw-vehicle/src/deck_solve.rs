//! 旋转大环内壁序列冲量与库仑摩擦求解器（无瞬间锁速、无姿态强行对齐）。
use crate::craft::CraftId;
use crate::deck::{DeckContactReport, RingDeck, CRAFT_MAT_ID};
use mw_physics::contact::{solve_contact, ContactInput};
use mw_physics::{ContactState, MaterialDef, MaterialId};
use rapier3d::prelude::{RigidBody, Vector};

/// 序列冲量求解的迭代次数。
const ITERATIONS: usize = 4;
/// 触发弹性恢复的最小法向撞击速度（格/秒），避免连续贴壁滑移产生微弹跳。
const RESTITUTION_THRESHOLD: f64 = 0.5;
/// 单步最大法向防穿透位置修正（格）。
const MAX_POS_CORRECTION: f64 = 0.5;

struct ContactSlot {
    point: Vector,
    normal: Vector,
    pen: f64,
    v_deck: Vector,
    initial_vn: f64,
    k_n: f64,
    effective: MaterialDef,
    mat_id: MaterialId,
    accum_jn: f64,
    accum_jf: [f64; 3],
    state: ContactState,
    rel_tangent_vel: [f64; 3],
}

pub(crate) fn solve_craft_against_decks(
    id: CraftId,
    body: &mut RigidBody,
    corners: &[Vector],
    decks: &[RingDeck],
    dt: f32,
) -> Vec<DeckContactReport> {
    let mut slots = Vec::new();
    let inv_m = f64::from(1.0 / body.mass().max(1e-6));
    let inv_i = body
        .mass_properties()
        .local_mprops
        .world_inv_inertia(body.rotation());
    let (at, rot, com) = (body.translation(), *body.rotation(), body.center_of_mass());

    for deck in decks {
        if deck.inner_radius <= 0.0 || deck.half_width <= 0.0 || deck.shell_thickness <= 0.0 {
            continue;
        }
        let effective = deck.effective_material();
        for &local_corner in corners {
            let p = at + rot * local_corner;
            let p64 = wide(p);
            let q = deck.pose.point_in(p64);
            if q[2].abs() > deck.half_width {
                continue;
            }
            let r = q[0].hypot(q[1]);
            let pen = r - deck.inner_radius;
            // 仅接触内壁壳层带：环孔内部与外壳以外绝不施加任何力或力矩。
            if pen < 0.0 || pen > deck.shell_thickness || r < 1e-6 {
                continue;
            }
            let n = narrow(deck.pose.way_out([-q[0] / r, -q[1] / r, 0.0]));
            let v_deck = narrow(deck.pose.surface_velocity(p64));
            let v_rel = body.velocity_at_point(p) - v_deck;
            let rn = (p - com).cross(n);
            let k_n = inv_m + f64::from(rn.dot(inv_i * rn));
            slots.push(ContactSlot {
                point: p,
                normal: n,
                pen,
                v_deck,
                initial_vn: f64::from(v_rel.dot(n)),
                k_n: k_n.max(1e-9),
                effective,
                mat_id: deck.material_id.clone(),
                accum_jn: 0.0,
                accum_jf: [0.0; 3],
                state: ContactState::None,
                rel_tangent_vel: [0.0; 3],
            });
        }
    }
    if slots.is_empty() {
        return Vec::new();
    }

    let craft_id = MaterialId(CRAFT_MAT_ID.to_owned());
    for _ in 0..ITERATIONS {
        // 先统一求解各接触点法向冲量，避免非对称先后顺序在共转静站时制造虚假切向力矩。
        for s in &mut slots {
            let v_rel = body.velocity_at_point(s.point) - s.v_deck;
            let vn = f64::from(v_rel.dot(s.normal));
            let target_vn = if s.initial_vn < -RESTITUTION_THRESHOLD {
                -f64::from(s.effective.restitution) * s.initial_vn
            } else {
                0.0
            };
            let djn = (target_vn - vn) / s.k_n;
            let prev_jn = s.accum_jn;
            s.accum_jn = (prev_jn + djn).max(0.0);
            let apply_jn = (s.accum_jn - prev_jn) as f32;
            if apply_jn.abs() > 0.0 {
                body.apply_impulse_at_point(s.normal * apply_jn, s.point, true);
            }
        }
        for s in &mut slots {
            let v_rel = body.velocity_at_point(s.point) - s.v_deck;
            let v_t = v_rel - s.normal * v_rel.dot(s.normal);
            let r_arm = s.point - body.center_of_mass();
            let t_hat = v_t
                .try_normalize()
                .or_else(|| narrow(s.accum_jf).try_normalize())
                .unwrap_or(Vector::X);
            let rt = r_arm.cross(t_hat);
            let k_t = (inv_m + f64::from(rt.dot(inv_i * rt))).max(1e-9);
            let input = ContactInput {
                contacting: s.accum_jn > 0.0,
                mass: (1.0 / k_t) as f32,
                dt,
                normal_local: [s.normal.x, s.normal.y, s.normal.z],
                normal_load: (s.accum_jn / f64::from(dt)) as f32,
                rel_vel_local: [v_t.x, v_t.y, v_t.z],
                external_tangent_impulse: s.accum_jf.map(|c| -c as f32),
                material_a: craft_id.clone(),
                material_b: s.mat_id.clone(),
                effective: s.effective,
            };
            if let Ok(res) = solve_contact(&input) {
                let new_jf = res.friction_impulse.map(f64::from);
                let djf = Vector::new(
                    (new_jf[0] - s.accum_jf[0]) as f32,
                    (new_jf[1] - s.accum_jf[1]) as f32,
                    (new_jf[2] - s.accum_jf[2]) as f32,
                );
                if djf.length_squared() > 0.0 {
                    body.apply_impulse_at_point(djf, s.point, true);
                }
                s.accum_jf = new_jf;
                s.state = res.state;
                s.rel_tangent_vel = res.rel_tangent_vel.map(f64::from);
            }
        }
    }

    // 仅沿内法线柔和退出几何穿透，不修改朝向、速度或角速度，避免产生虚假吸附。
    if let Some(deepest) = slots.iter().max_by(|a, b| a.pen.total_cmp(&b.pen)) {
        let shift = deepest.pen.min(MAX_POS_CORRECTION) as f32;
        if shift > 0.0 {
            body.set_translation(body.translation() + deepest.normal * shift, true);
        }
    }

    slots
        .into_iter()
        .map(|s| DeckContactReport {
            craft: id,
            point: wide(s.point),
            normal: wide(s.normal),
            rel_tangent_vel: s.rel_tangent_vel,
            normal_impulse: s.accum_jn,
            friction_impulse: s.accum_jf,
            state: s.state,
        })
        .collect()
}

fn wide(v: Vector) -> [f64; 3] {
    [f64::from(v.x), f64::from(v.y), f64::from(v.z)]
}

fn narrow(v: [f64; 3]) -> Vector {
    Vector::new(v[0] as f32, v[1] as f32, v[2] as f32)
}
