//! 旋转居住舱单步物理求解：参考系惯性项（离心、科里奥利、欧拉）与库仑接触摩擦。
//!
//! 本模块把 `mw-physics` 的参考系加速度与无状态库仑接触/摩擦求解器接到大环和独立圆筒表面上。
//! 显式约束与三态接触快照见 [`crate::habitat_constraint`]。
use crate::habitat_constraint::{ring_force_source, HabitatContact, SurfaceConstraint};
use mw_physics::contact::{resolve_material_pair, solve_contact, ContactInput};
use mw_physics::{
    frame_accel_general, integrate_step_local, project_to_grid, restore_ring_state, ContactResult,
    ContactState, FrameSample, MaterialDef, MaterialId,
};
use mw_player::PlayerConfig;
use mw_ring::Zone;
use mw_space::{Grid, Mover, Placed};

/// 旋转表面质点接触输入（标准大环与独立圆筒共用）。
#[derive(Clone, Debug)]
pub struct SurfaceContactInput {
    /// 物体质量（正有限单位）。
    pub mass: f64,
    /// 脚底是否几何接触表面。
    pub feet_touching: bool,
    /// 脚底离支撑面的间隙（格）。
    pub gap: f64,
    /// 当前表面所在分区（仅用于标注受力来源）。
    pub zone: Zone,
    /// 材质 A（物体）。
    pub material_a: MaterialId,
    /// 材质 B（支撑面）。
    pub material_b: MaterialId,
    /// 有效配对材质参数。
    pub effective: MaterialDef,
    /// 可选的显式附着约束。
    pub constraint: Option<SurfaceConstraint>,
    /// 可选的主动切向目标速度（随体直角基底；为 `None` 时无主动推蹬）。
    pub wish_vel_local: Option<[f64; 3]>,
}

/// 旋转表面质点单步求解（标准大环与独立圆筒共用同一套参考系与库仑摩擦）。
///
/// - `up_local` 为随体直角基底中指向支撑面外侧（头顶方向）的单位法线。
/// - `surface_curvature_up` 为沿当前切向运动时维持在曲面上所需的 `+up` 加速度
///   （内甲板为 `+v_along² / r`，外甲板为 `-v_along² / r`）。
pub fn step_rotating_point(
    sample: &FrameSample,
    pos_local: &mut [f64; 3],
    vel_local: &mut [f64; 3],
    up_local: [f64; 3],
    surface_curvature_up: f64,
    input: &SurfaceContactInput,
    dt: f64,
) -> (HabitatContact, ContactResult) {
    let breakdown = frame_accel_general(sample, *pos_local, *vel_local);
    let mut a_eff = breakdown.total;
    let constraint_pull = input
        .constraint
        .map_or(0.0, |c| c.effective_pull(input.gap));
    let mut constrained = constraint_pull > 0.0;
    if constrained {
        a_eff = sub_vec(a_eff, scale_vec(up_local, constraint_pull));
    }

    let a_n = dot(a_eff, up_local);
    let pure_a_n = dot(breakdown.total, up_local);
    let pure_req = surface_curvature_up - pure_a_n;
    if constrained && pure_req < 0.0 {
        let needed_pull = (-pure_req).max(0.0);
        if let Some(c) = input.constraint {
            if !c.within_limit(needed_pull) {
                constrained = false;
                a_eff = breakdown.total;
            }
        }
    }

    let a_n_eff = if constrained { a_n } else { pure_a_n };
    let v_n = dot(*vel_local, up_local);
    let pressing = input.feet_touching && v_n <= 1e-6;
    let load_per_mass = if pressing {
        (surface_curvature_up - a_n_eff).max(0.0)
    } else {
        0.0
    };

    let a_t = sub_vec(a_eff, scale_vec(up_local, a_n_eff));
    let ext_t = scale_vec(a_t, input.mass * dt);
    let rel_v = match input.wish_vel_local {
        Some(wish) if load_per_mass > 0.0 => sub_vec(*vel_local, wish),
        _ => *vel_local,
    };
    let c_in = ContactInput {
        contacting: pressing && load_per_mass > 0.0,
        mass: input.mass as f32,
        dt: dt as f32,
        normal_local: to_f32(up_local),
        normal_load: (input.mass * load_per_mass) as f32,
        rel_vel_local: to_f32(rel_v),
        external_tangent_impulse: to_f32(ext_t),
        material_a: input.material_a.clone(),
        material_b: input.material_b.clone(),
        effective: input.effective,
    };
    let result = solve_contact(&c_in).unwrap_or(ContactResult {
        state: ContactState::None,
        normal_local: to_f32(up_local),
        normal_load: 0.0,
        rel_tangent_vel: [0.0; 3],
        friction_impulse: [0.0; 3],
        material_a: input.material_a.clone(),
        material_b: input.material_b.clone(),
    });

    let supported = pressing && load_per_mass > 0.0;
    if supported {
        let fric_a = scale_vec(to_f64(result.friction_impulse), 1.0 / input.mass);
        let v_t = sub_vec(*vel_local, scale_vec(up_local, v_n));
        *vel_local = add_vec(add_vec(v_t, scale_vec(a_t, dt)), fric_a);
        *pos_local = add_vec(*pos_local, scale_vec(*vel_local, dt));
    } else {
        let mut eff_sample = *sample;
        if constrained {
            eff_sample.gravity_local = sub_vec(
                eff_sample.gravity_local,
                scale_vec(up_local, constraint_pull),
            );
        }
        integrate_step_local(&eff_sample, pos_local, vel_local, dt);
    }

    let source = ring_force_source(input.zone, load_per_mass, constrained);
    let contact = HabitatContact {
        in_volume: true,
        feet_touching: input.feet_touching,
        normal_load_per_mass: load_per_mass,
        state: result.state,
        constrained,
        friction_impulse: to_f64(result.friction_impulse),
        force_source: Some(source),
    };
    (contact, result)
}

/// 在 [`Placed`] 环形空间上推进一个固定物理步：还原真实半径与直角基底，解算后投回格子。
pub fn step_ring_point(
    placed: &Placed,
    sample: &FrameSample,
    mover: &mut Mover,
    input: &SurfaceContactInput,
    dt: f64,
) -> (HabitatContact, ContactResult) {
    let mut phys = restore_ring_state(&placed.grid, *mover);
    let (along, up) = (phys.axes[0], phys.axes[1]);
    let r_axis = phys.pos_local[0].hypot(phys.pos_local[1]);
    let curvature_up = if r_axis > 1e-9 {
        let r_hat = [phys.pos_local[0] / r_axis, phys.pos_local[1] / r_axis, 0.0];
        let v_along = dot(phys.vel_local, along);
        -(v_along * v_along / r_axis) * dot(r_hat, up)
    } else {
        0.0
    };
    let h_before = mover.at[1];
    let (contact, result) = step_rotating_point(
        sample,
        &mut phys.pos_local,
        &mut phys.vel_local,
        up,
        curvature_up,
        input,
        dt,
    );
    let mut next = project_to_grid(&placed.grid, phys.pos_local, phys.vel_local);
    // 仅在受压支撑时把曲面微偏贴回当前甲板高度；失重或脱离时不做任何强制贴地。
    if contact.is_supported() {
        next.at[1] = h_before;
        next.velocity[1] = 0.0;
    }
    *mover = next;
    (contact, result)
}

/// 使用 `mw-player` 配置解析玩家鞋底与地面材质的有效摩擦参数。
#[must_use]
pub fn resolve_player_surface(cfg: &PlayerConfig, ground_id: &MaterialId) -> MaterialDef {
    let player_id = MaterialId("base:player".to_owned());
    let ground_def = cfg.surface_material(ground_id);
    let overrides = cfg.material_overrides();
    resolve_material_pair(
        &player_id,
        cfg.player_material,
        ground_id,
        ground_def,
        &overrides,
    )
    .unwrap_or(ground_def)
}

/// 查询环面格子坐标对应的截面分区。
#[must_use]
pub fn zone_at(grid: &Grid, at: [f64; 3]) -> Zone {
    match grid {
        Grid::Ring(shape) => shape.zone(at[2]),
        Grid::Straight => Zone::Inner,
    }
}

pub(crate) fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn add_vec(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub_vec(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale_vec(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn to_f32(v: [f64; 3]) -> [f32; 3] {
    [v[0] as f32, v[1] as f32, v[2] as f32]
}

fn to_f64(v: [f32; 3]) -> [f64; 3] {
    [f64::from(v[0]), f64::from(v[1]), f64::from(v[2])]
}
