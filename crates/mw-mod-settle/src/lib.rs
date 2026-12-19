//! 离线追帧结算接线模块。
//!
//! 仅依赖 `mw-runtime` 与 `mw-settle`，不直接依赖 `mw-save` 或其他 `mw-mod-*` 模块；
//! 提供预算推进适配器 [`catch_up_world`]、稳态周期跳过判定接口 [`SteadyOracle`]，
//! 以及管理觉醒计划、基地追帧进度与压实通知日志的系统 [`SettleSystem`]。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod catchup;
mod cmd;
mod system;

use mw_runtime::{BuildError, Builder, Module};
pub use mw_settle::Policy;

pub use catchup::{
    catch_up_world, CatchUpError, CatchUpOutcome, NoSteady, RuntimeSteady, SteadyOracle,
    WorldCatchUp,
};
pub use mw_settle::{Note, NoteKind, Progress, Report, SteadyRun};
pub use system::{BaseDue, BaseProgress, SettleSnapshot, SettleSystem};

/// 结算模块与系统共用的稳定标识。
pub const SETTLE_ID: &str = "base:settle";

/// 将离线追帧调度与进度账本接入世界底座的模块。
#[derive(Clone, Copy, Debug, Default)]
pub struct SettleModule {
    policy: Policy,
}

impl SettleModule {
    /// 使用指定休眠策略构造结算模块。
    pub fn new(policy: Policy) -> Self {
        Self { policy }
    }
}

impl Module for SettleModule {
    fn id(&self) -> &'static str {
        SETTLE_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(SettleSystem::with_policy(self.policy))
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "settle",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["settle"],
    domains: &[SETTLE_ID],
};
