//! 接触与摩擦求解扩展位（由 #2482 交付）。
//!
//! 本模块预留给无状态库仑接触/摩擦求解器与材质配对查询，
//! 共用本包已定义的 [`crate::MaterialId`]、[`crate::MaterialDef`]、
//! [`crate::MaterialPairOverride`]、[`crate::ContactState`]、[`crate::ContactResult`]
//! 与 [`crate::PhysicsError`]。
//!
//! 方向约定：
//! - `normal_local` 指向物体受力侧的单位法线（随体轴）。
//! - `normal_load` 为受压法向支持载荷（质量 × 格/秒²，≥ 0）；为零或分离时不产生摩擦。
//! - `rel_tangent_vel` 为物体相对支撑表面的切向速度（格/秒）。
//! - `friction_impulse` 为本步施加给物体的切向摩擦冲量（质量 × 格/秒），不得反向加速或增加能量。
