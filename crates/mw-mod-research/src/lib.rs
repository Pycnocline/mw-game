//! 研究解锁图与能级成长接线模块。
//!
//! 仅依赖 `mw-runtime` 与 `mw-research`，不直接依赖 `mw-save` 或其他 `mw-mod-*` 模块；
//! 托管研究图加载、研究台队列与样品校验、算力按刻分配、能级门禁、`ResearchUnlocked` 事件发布、只读快照与二进制持久化。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod codec;
mod commands;
mod model;
mod system;

use mw_runtime::{BuildError, Builder, Module};

pub use model::{JobView, ResearchSnapshot, ResearchUnlocked};
pub use mw_research::{Pause, Verdict};
pub use system::ResearchSystem;

/// 研究解锁与能级成长模块共用的稳定标识。
pub const RESEARCH_ID: &str = "base:research";

/// 将研究解锁图与实验台算力系统接入世界底座的模块。
#[derive(Clone, Copy, Debug, Default)]
pub struct ResearchModule;

impl Module for ResearchModule {
    fn id(&self) -> &'static str {
        RESEARCH_ID
    }

    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(ResearchSystem::empty())
    }
}
