//! 生物同步第 2 步的传输层：`MWA2` 请求回复格式、服务端和网络客户端。
//!
//! 服务端 [`PartitionService`] 把订阅代次表、分区历史和快照暂存串起来，客户端 [`PartClient`]
//! 持有镜像并生成请求、应用回复。两端都只依赖 [`super::partition`] 的数据层。
//! 设计见 `docs/design/foundation/actor-sync-authorization.md`。
#![deny(missing_docs)]
mod answer;
mod client;
mod codec;
mod decode;
mod live;
mod msg;
mod service;
mod stats;
pub use stats::PartitionStats;
#[cfg(test)]
mod tests_codec;
#[cfg(test)]
mod tests_codec_limits;
#[cfg(test)]
mod tests_edges;
#[cfg(test)]
mod tests_order;
#[cfg(test)]
mod tests_paging;
#[cfg(test)]
mod tests_review;
#[cfg(test)]
mod tests_service;
#[cfg(test)]
mod tests_util;
mod transport;
mod validate;

pub use client::PartClient;
pub use codec::encode_request;
pub use decode::decode_reply;
pub(crate) use msg::REQUEST;
pub use msg::{ChunkReply, Item, PartReport, PartRequest, Payload, Reply, Status, TableUpdate};
pub use service::{PartitionConfig, PartitionService};
pub use transport::{sync_partition, sync_partition_with};
