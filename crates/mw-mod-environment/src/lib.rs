//! 环境域：时间与天气的唯一写者，状态域 `base:environment` v1。
//!
//! 载荷与单机 `environment` v1（`mw_save::EnvironmentSave`，即
//! `mw_world::environment::Environment::to_bytes`）逐字节相同，两种宿主互读。
//! 天气推进、设时、睡眠跳夜的规则全部来自 `mw-world::environment`，本包只做接线。
//!
//! 实现 [`mw_runtime::Domain`]：[`EnvironmentDomain::check`] 在只读视图 [`EnvironmentRead`] 上
//! 核对 [`Intent`]，`apply` 在 [`EnvironmentStage`]（绝对写入）上叠加，[`commit`] 对已核对的
//! 修订不会失败。作用域为整域 `Whole`，守恒账为空。
//!
//! 全局时钟在本域之外：`Advance` 的 `until_ms` 由宿主传入，本域不读时钟。
//! 多维度时每个维度实例各持一个 [`EnvironmentState`]（各自的昼夜长度与天气），互不引用。
//! 设时、冻结昼夜与跳夜只改太阳相位（`solar_offset_ms`），绝不改 `sim_ms`，
//! 也不快进熔炉、生物或工业；睡觉所需的“全员入睡、床有效”由编排层校验，本域只管跳夜。
//! 冻结标志与天气种子不在 v1 载荷里（与单机一致），读档后冻结回到未冻结。
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod commit;
mod domain;
mod read;
mod stage;
mod state;
mod system;

#[cfg(test)]
mod tests;

pub use commit::commit;
pub use domain::{EnvironmentDomain, Intent, Op};
pub use read::EnvironmentRead;
pub use stage::EnvironmentStage;
pub use state::EnvironmentState;
pub use system::{EnvironmentModule, EnvironmentSnapshot, EnvironmentSystem};

/// 环境域、系统与模块共用的稳定标识。
pub const ENVIRONMENT_ID: &str = "base:environment";

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "environment",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["environment"],
    domains: &[ENVIRONMENT_ID],
};
