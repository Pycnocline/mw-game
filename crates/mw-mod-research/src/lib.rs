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

pub use model::{JobView, ResearchSnapshot, ResearchUnlocked, Wanted};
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
        let mut system = ResearchSystem::empty();
        system.graph_text = include_str!("../../mw-research/data/research.txt").to_owned();
        system.graph = mw_research::ResearchGraph::parse(&system.graph_text)
            .map_err(|e| BuildError::Invalid(format!("{e:?}")))?;
        system.lab = mw_research::Lab::new(system.graph.clone());
        b.registry().kind("research");
        b.registry().ids(
            "research",
            system
                .graph
                .layers()
                .into_iter()
                .flatten()
                .map(|id| format!("base:{}", id.replace('.', "_"))),
        )?;
        b.registry().kind("block");
        b.registry().ids(
            "block",
            ["base:research_bench_t3".into(), "base:compute_rack".into()],
        )?;
        b.system(system)
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "research",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["research"],
    domains: &[RESEARCH_ID],
};
