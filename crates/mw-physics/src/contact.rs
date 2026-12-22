//! 无状态库仑接触与摩擦求解器，以及默认/覆盖材质配对查询。
//!
//! 共用本包已定义的 [`MaterialId`]、[`MaterialDef`]、[`MaterialPairOverride`]、
//! [`ContactState`]、[`ContactResult`] 与 [`PhysicsError`]。
//!
//! 方向约定：
//! - `normal_local` 指向物体受力侧的单位法线（随体轴）。
//! - `normal_load` 为受压法向支持载荷（质量 × 格/秒²，≥ 0）；为零或分离时不产生摩擦。
//! - `rel_vel_local` 为物体相对支撑表面的速度（格/秒）。
//! - `external_tangent_impulse` 为本步作用在物体上的外部切向冲量（例如重力沿斜面的分量或非惯性系伪力）。
//! - `friction_impulse` 为本步施加给物体的切向摩擦冲量（质量 × 格/秒），不得反向加速或增加能量。
use crate::math::{add, dot, len, scale, sub, unit};
use crate::{
    canonical_pair, ContactResult, ContactState, MaterialDef, MaterialId, MaterialPairOverride,
    PhysicsError,
};

/// 判定切向需求是否落在静摩擦锥内的相对浮点容差。
const CONE_REL_EPS: f64 = 1e-9;

/// 按默认确定性公式合成两种材质的有效参数。
///
/// 公式：`μs_eff = sqrt(μs_a * μs_b)`，`μk_eff = sqrt(μk_a * μk_b)`，`e_eff = min(e_a, e_b)`。
///
/// # Errors
///
/// 任一输入材质含负值、非有限数或恢复系数越界时返回 [`PhysicsError::InvalidValue`]。
pub fn default_material_pair(a: MaterialDef, b: MaterialDef) -> Result<MaterialDef, PhysicsError> {
    a.validate()?;
    b.validate()?;
    Ok(MaterialDef {
        static_friction: (f64::from(a.static_friction) * f64::from(b.static_friction)).sqrt()
            as f32,
        kinetic_friction: (f64::from(a.kinetic_friction) * f64::from(b.kinetic_friction)).sqrt()
            as f32,
        restitution: a.restitution.min(b.restitution),
    })
}

/// 解析两种材质的有效配对参数：先查无序覆盖表，未命中时使用 [`default_material_pair`]。
///
/// # Errors
///
/// 输入材质或命中的覆盖参数无效时返回 [`PhysicsError::InvalidValue`]。
pub fn resolve_material_pair(
    a_id: &MaterialId,
    a_def: MaterialDef,
    b_id: &MaterialId,
    b_def: MaterialDef,
    overrides: &[MaterialPairOverride],
) -> Result<MaterialDef, PhysicsError> {
    a_def.validate()?;
    b_def.validate()?;
    let key = canonical_pair(a_id.clone(), b_id.clone());
    for entry in overrides {
        let entry_key = canonical_pair(entry.pair.0.clone(), entry.pair.1.clone());
        if entry_key == key {
            entry.effective.validate()?;
            return Ok(entry.effective);
        }
    }
    default_material_pair(a_def, b_def)
}

/// 根据物体质量、随体系有效比力和接触法线计算受压法向支持载荷（≥ 0）。
///
/// 当有效比力指向支撑面外侧（分离倾向）时返回 `0.0`。
///
/// # Errors
///
/// 质量非正/非有限、加速度非有限或法线无效时返回 [`PhysicsError::InvalidValue`]。
pub fn normal_load_from_accel(
    mass: f32,
    accel_local: [f32; 3],
    normal_local: [f32; 3],
) -> Result<f32, PhysicsError> {
    validate_positive_finite(mass, "质量")?;
    let a = to_f64(accel_local);
    if !all_finite_f64(a) {
        return Err(PhysicsError::InvalidValue("加速度包含非有限数值".into()));
    }
    let n = validate_normal(normal_local)?;
    let compressive = (-dot(a, n)).max(0.0);
    Ok((f64::from(mass) * compressive) as f32)
}

/// 单步无状态库仑接触与摩擦求解输入。
#[derive(Clone, Debug, PartialEq)]
pub struct ContactInput {
    /// 当前是否实际接触且未分离。
    pub contacting: bool,
    /// 物体质量（正有限无量纲单位）。
    pub mass: f32,
    /// 当前物理步长（秒，正有限）。
    pub dt: f32,
    /// 指向物体受力侧的接触法线（随体轴，求解前归一化）。
    pub normal_local: [f32; 3],
    /// 受压法向支持载荷（质量 × 格/秒²，≥ 0）。
    pub normal_load: f32,
    /// 接触点物体相对支撑表面的速度（格/秒，随体轴）。
    pub rel_vel_local: [f32; 3],
    /// 本步作用于物体的外部切向冲量（如重力切向分量或非惯性系伪力，质量 × 格/秒）。
    pub external_tangent_impulse: [f32; 3],
    /// 材质 A 标识。
    pub material_a: MaterialId,
    /// 材质 B 标识。
    pub material_b: MaterialId,
    /// 生效的配对材质参数（静/动摩擦与恢复系数）。
    pub effective: MaterialDef,
}

/// 求解单个接触步的库仑静/动摩擦冲量与状态。
///
/// 规则：
/// - 只有受压且未分离（`contacting && normal_load > 0`）的接触产生摩擦。
/// - 两个切向轴共用同一个各向同性二维圆锥上限：`μs * Jn`（静）与 `μk * Jn`（动）。
/// - 所需止滑冲量 `|J_req| <= μs * Jn` 时进入 [`ContactState::Static`]，施加 `J_req` 锁住相对滑移；
///   否则进入 [`ContactState::Sliding`]，沿反对相对/即将滑移的方向施加 `min(μk * Jn, |J_req|)`，
///   在跨零步直接收归零速，避免反向加速或符号振荡。
///
/// # Errors
///
/// 存在负值、非有限数、非正质量/步长或零法线时返回 [`PhysicsError::InvalidValue`]。
pub fn solve_contact(input: &ContactInput) -> Result<ContactResult, PhysicsError> {
    validate_positive_finite(input.mass, "质量")?;
    validate_positive_finite(input.dt, "物理步长")?;
    if !input.normal_load.is_finite() || input.normal_load < 0.0 {
        return Err(PhysicsError::InvalidValue(
            "法向支持载荷必须为有限非负数".into(),
        ));
    }
    input.effective.validate()?;
    let n = validate_normal(input.normal_local)?;
    let rel_v = to_f64(input.rel_vel_local);
    let ext_j = to_f64(input.external_tangent_impulse);
    if !all_finite_f64(rel_v) || !all_finite_f64(ext_j) {
        return Err(PhysicsError::InvalidValue(
            "相对速度或外部冲量包含非有限数值".into(),
        ));
    }
    let rel_t = project_tangent(rel_v, n);
    let ext_t = project_tangent(ext_j, n);
    let normal_out = to_f32(n);
    let rel_t_out = to_f32(rel_t);

    if !input.contacting || input.normal_load == 0.0 {
        return Ok(ContactResult {
            state: ContactState::None,
            normal_local: normal_out,
            normal_load: 0.0,
            rel_tangent_vel: rel_t_out,
            friction_impulse: [0.0; 3],
            material_a: input.material_a.clone(),
            material_b: input.material_b.clone(),
        });
    }

    let mass = f64::from(input.mass);
    let dt = f64::from(input.dt);
    let jn = f64::from(input.normal_load) * dt;
    let max_static = f64::from(input.effective.static_friction) * jn;
    let max_kinetic = f64::from(input.effective.kinetic_friction) * jn;

    // 无摩擦时物体相对表面自由运动所需的切向总冲量（与摩擦反向）。
    let free_momentum_t = add(scale(rel_t, mass), ext_t);
    let j_needed = scale(free_momentum_t, -1.0);
    let needed_len = len(j_needed);
    let static_tol = max_static * (1.0 + CONE_REL_EPS);

    let (state, j_fric) = if needed_len <= static_tol {
        (ContactState::Static, j_needed)
    } else if needed_len > 0.0 {
        let mag = max_kinetic.min(needed_len);
        (ContactState::Sliding, scale(j_needed, mag / needed_len))
    } else {
        (ContactState::Static, [0.0; 3])
    };

    Ok(ContactResult {
        state,
        normal_local: normal_out,
        normal_load: input.normal_load,
        rel_tangent_vel: rel_t_out,
        friction_impulse: to_f32(j_fric),
        material_a: input.material_a.clone(),
        material_b: input.material_b.clone(),
    })
}

fn project_tangent(v: [f64; 3], n: [f64; 3]) -> [f64; 3] {
    sub(v, scale(n, dot(v, n)))
}

fn validate_positive_finite(value: f32, label: &str) -> Result<(), PhysicsError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(PhysicsError::InvalidValue(format!("{label}必须为正有限值")));
    }
    Ok(())
}

fn validate_normal(normal: [f32; 3]) -> Result<[f64; 3], PhysicsError> {
    let n = to_f64(normal);
    unit(n).ok_or_else(|| PhysicsError::InvalidValue("接触法线必须为非零有限向量".into()))
}

fn all_finite_f64(v: [f64; 3]) -> bool {
    v.iter().all(|c| c.is_finite())
}

fn to_f64(v: [f32; 3]) -> [f64; 3] {
    [f64::from(v[0]), f64::from(v[1]), f64::from(v[2])]
}

fn to_f32(v: [f64; 3]) -> [f32; 3] {
    [v[0] as f32, v[1] as f32, v[2] as f32]
}
