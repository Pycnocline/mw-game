//! 生物同步第 2 步的数据层：分区增量历史与客户端合并规则。
//!
//! 只含纯数据结构，不碰网络、票据和世界；`MWA2` 请求、授权与快照分页由后续 PR 接入。
//! 设计见 `docs/design/foundation/actor-sync-authorization.md`。
//!
//! - [`History`]（服务端）：每个三维区块一条增量流，带独立修订号和流代次；全服共用单调的
//!   发布序号，同一次发布里的事件共享一个序号；全服历史字节有上限，超限从占用最多的区块淘汰最旧帧。
//! - [`Mirror`]（客户端）：按（区块，驻留号，发布序号）合并事件，迟到和乱序的旧事件不会
//!   覆盖当前状态，也不会误删。
#![deny(missing_docs)]
mod batch;
mod event;
mod history;
mod mirror;
mod mirror_sync;
mod snapshot;
mod snapshot_types;
mod subs;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_batch;
#[cfg(test)]
mod tests_client;
#[cfg(test)]
mod tests_history;
#[cfg(test)]
mod tests_sync;

pub use event::{Event, Op};
pub use history::{Frame, History, HistoryConfig, HistoryStats, Read};
pub use mirror::{Mirror, Pose, Tracked, DEFAULT_GONE_CAP};
pub use mirror_sync::{SnapKey, Stage, Synced};
pub use snapshot::SnapshotStore;
pub use snapshot_types::{PageResult, Refuse, SnapshotId, StoreConfig, StoreStats, Version};
pub use subs::{Access, Subscriptions};
