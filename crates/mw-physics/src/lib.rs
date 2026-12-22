//! 底座统一物理规则库：多星球重力场、固定时间步、参考系惯性项与共享契约类型。
//!
//! 本包是无图形、无运行时、无窗口依赖的纯规则库，供普通世界、附着空间、载具、掉落物
//! 与后续模组接口共用同一套物理规则与数据契约。
//!
//! # 依赖边界
//!
//! - 只依赖项目自有的纯规则库 `mw-motion`、`mw-ring`、`mw-space`。
//! - 不依赖 `mw-runtime`、`mw-world`、玩法包、网络库或图形库。
//! - 所有计算只依赖游戏时间与显式输入，不读取墙钟。
//!
//! # 单位约定
//!
//! - 长度：格（方块边长 `1.0`）
//! - 时间：物理步为有理 `120 Hz`（`dt = 1/120` 秒，6 步恰好等于 `50 ms`）；
//!   业务与存档时刻为整数毫秒。
//! - 角度、角速度、角加速度：弧度、`rad/s`、`rad/s²`。
//!   `mw_motion::Drive` 的转动按圈计，经适配器换算为弧度时乘 `2π`。
//! - 质量：正有限无量纲项目质量单位。
//!
//! # 接触与摩擦扩展位
//!
//! 无状态库仑接触/摩擦求解器与材质配对查询将在 [`contact`] 模块落地（见 #2482），
//! 复用本包导出的 [`MaterialId`]、[`MaterialDef`]、[`MaterialPairOverride`]、
//! [`ContactState`]、[`ContactResult`] 与 [`PhysicsError`]。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod contact;
mod frame;
mod gravity;
mod math;
mod registry;
mod registry_defaults;
mod registry_frozen;
mod requests;
mod requests_support;
mod space_adapter;
mod step;
mod types;

pub use frame::{
    drive_deriv, drive_spin_vectors, frame_accel, frame_accel_general, frame_sample_from_pose,
    frame_sample_from_rig, integrate_step_inertial, integrate_step_local,
    sample_from_adjacent_poses, FrameAccelBreakdown, FrameAnchor, InertialState,
};
pub use gravity::{
    free_fall_accel, DimensionId, GravityField, GravitySample, GravityTable, UniformGravity,
    DEFAULT_BASE_GRAVITY, DEFAULT_DIRECTION,
};
pub use registry::{PhysicsRegistryBuilder, DEFAULT_MATERIAL_ID, PHYSICS_API_VERSION};
pub use registry_frozen::{OverrideRecord, PhysicsRegistry};
pub use requests::{ForceAuthority, ForceQueue, ForceSettlement};
pub use requests_support::{
    query_contact, query_frame_sample, query_gravity, TargetEntry, TargetTable,
};
pub use space_adapter::{
    enter_frame, frame_sample_for_placed, leave_frame, project_to_grid, restore_ring_state,
    step_in_placed_frame, RingPhysicalState,
};
pub use step::{StepClock, FIXED_DT, PHYSICS_HZ, STEPS_PER_TICK_50MS, TICK_MS_50};
pub use types::{
    canonical_pair, ContactResult, ContactState, ForceRequest, FrameSample, MaterialDef,
    MaterialId, MaterialPairOverride, PhysicsError,
};
