//! 地形域：唯一写格子的规则。放置、移除、门的两半一并切换，不含玩法编排。
//!
//! 自实时权威服务端的 `TerrainSystem`（状态域 `base:terrain` v1）抽出规则与编码，
//! 实现 [`mw_runtime::Domain`]：`check` 在只读视图 [`TerrainRead`] 上核对意图并给出计划，
//! `apply` 在视图加已暂存差量上叠加成绝对写入的 [`TerrainStage`]，[`commit`] 把差量交给宿主存储
//! [`TerrainWrite`] 并推进区块修订，对已核对的修订不会失败。
//!
//! 守恒账：本域只搬动格子，不凭空产生物品，`check` 返回空账。破坏掉落（`BlockDrop`）、
//! 工具磨损与放置扣料（`Consume`）由玩家域与操作表按 [`BreakSpec`] 记账。
//! 工具种类与档位在 [`BreakSpec`] 里给出，由操作表与手持物品比对，本域不读背包。
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod bed;
mod body;
mod codec;
mod commit;
mod domain;
mod spec;
mod stage;
mod view;

#[cfg(test)]
mod tests;

pub use bed::NO_ROOM as BED_NO_ROOM;
pub use body::{home, NO_ROOM};
pub use codec::{decode_v1, encode_v1, TerrainV1, STATE_VERSION};
pub use commit::{commit, BlockChange, TerrainState};
pub use domain::{Intent, TerrainDomain, TerrainPlan};
pub use spec::{break_spec_from, BreakSpec, ContainerKind};
pub use stage::TerrainStage;
pub use view::{chunk_of, BlockPos, TerrainRead, TerrainWrite};

/// 地形域与系统的稳定标识，同 `mw_runtime::System::name`。
pub const TERRAIN_ID: &str = "base:terrain";

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "terrain",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["terrain"],
    domains: &[TERRAIN_ID],
};
