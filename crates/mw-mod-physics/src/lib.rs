//! 物理域：流体与下落、支撑的待查队列、到期时刻和欠时，状态域 `base:physics` v1。
//!
//! 物理不直接写格子：[`PhysicsState::advance`] 在只读视图 [`PhysicsRead`] 上推进，
//! 产出拟议的格子变化 [`Proposed`]（绝对的“位置 := 方块”），由地形域提交。
//! 规则移植自 `mw_world` 的流体、重力方块与支撑方块，改成整数游戏毫秒固定步长：
//! 流体每 50 ms 一步，下落与支撑每 60 ms 一步。一次调度含补算至多 4 个流体步、3 个下落步，
//! 每步预算流体 256 格、灌水 4096 格、下落 1024 格、支撑 256 格。步骤严格按到期时刻先后执行，同刻先流体后下落；
//! 最早到期的一类步数用尽，本轮即停，欠时与队列原样留给下一轮，不丢时间。
//!
//! 领域契约实现见 [`PhysicsDomain`]：`check` 核对整域修订，`apply` 叠加成绝对的 [`PhysicsStage`]，
//! [`commit`] 对已核对的修订不会失败，守恒账为空。系统 [`PhysicsSystem`] 经命令载荷提交差量。
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod advance;
mod cells;
mod codec;
mod domain;
mod fall;
mod flood;
mod fluid;
mod leaves;
mod leaves_codec;
mod module;
mod notice;
mod stage;
mod state;
mod system;

#[cfg(test)]
mod tests;

pub use advance::Proposed;
pub use cells::{PhysicsRead, Pos};
pub use codec::{decode_v1, encode_v1, STATE_VERSION};
pub use domain::{commit, Intent, PhysicsDomain, PhysicsPlan, PhysicsView};
pub use fall::FallMode;
pub use leaves::{
    LEAF_BUDGET, LEAF_DEFER_STEPS, LEAF_FIRST_DELAY_STEPS, LEAF_STAGGER_STEPS, MAX_LEAF_DIST,
};
pub use module::PhysicsModule;
pub use stage::PhysicsStage;
pub use state::PhysicsState;
pub use system::{PhysicsSnapshot, PhysicsSystem};

/// 物理域与系统的稳定标识，同 `mw_runtime::System::name`。
pub const PHYSICS_ID: &str = "base:physics";
/// 流体步长，游戏毫秒。
pub const FLUID_STEP_MS: u64 = 50;
/// 下落与支撑步长，游戏毫秒。
pub const FALL_STEP_MS: u64 = 60;
/// 一次调度（含补算）至多推进的流体步数。
pub const MAX_FLUID_STEPS: u32 = 4;
/// 一次调度（含补算）至多推进的下落步数。
pub const MAX_FALL_STEPS: u32 = 3;
/// 每个流体步最多更新的格数。
pub const FLUID_BUDGET: usize = 256;
/// 每个流体步最多灌满的格数，见 [`PhysicsState::flood_after_blast`]。
pub const FLOOD_BUDGET: usize = 4096;
/// 爆炸停手这么多个流体步后开始灌水。
pub const FLOOD_DELAY_STEPS: u64 = 20;
/// 每个下落步最多检查的重力方块格数。一颗沙每落一格算一次，大坑边上的沙坡要在几秒内落定。
pub const GRAVITY_BUDGET: usize = 1024;
/// 每个下落步最多检查的支撑方块格数。
pub const SUPPORT_BUDGET: usize = 256;

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "physics",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["physics"],
    domains: &[PHYSICS_ID],
};
