//! 存档代号与清单（设计见 `docs/design/foundation/save-pipeline.md`）。
//!
//! 一次存档写一代新文件，文件名带代号且从不覆盖；`save.<N>.manifest` 最后写、最后 fsync，
//! 读档只认最大的完整一代。本模块只依赖 [`SaveIo`]，真实目录用 [`DirIo`]，崩溃测试用 [`FaultIo`]。
//! 第 2 步分片 A：核心机制，尚未接入 `DirStore` 与调用方。

mod commit;
mod commit_io;
mod fault;
mod io;
mod legacy;
mod manifest;
mod manifest_check;
mod manifest_parse;
mod names;
mod patrol;
mod region_ops;
mod store;

pub use commit::CommitTx;
pub use fault::{FaultIo, Tear};
pub use io::{DirIo, SaveIo};
pub use legacy::{import_legacy, import_legacy_io, LegacyImport};
pub use manifest::{FileRef, Manifest, MAX_VERSION as MAX_MANIFEST_VERSION};
pub use names::{is_managed, valid_slug, Pos3, MAIN_DIM};
pub use patrol::{PatrolHandle, PatrolState};
pub use region_ops::RegionDeltaInfo;
pub use store::GenStore;
