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
pub use codec::{encode_request, encode_scoped_request};
pub use decode::decode_reply;
pub(crate) use msg::REQUEST;
pub use msg::{ChunkReply, Item, PartReport, PartRequest, Payload, Reply, Status, TableUpdate};
pub use service::{PartitionConfig, PartitionService};
pub use transport::{sync_partition, sync_partition_scoped, sync_partition_with};

use super::partition::Access;
use anyhow::{ensure, Result};
use mw_session::PlayerId;
use mw_world::ChunkPos;
use tokio::io::{AsyncRead, AsyncReadExt};

impl PartitionService {
    pub(crate) async fn respond(&self, reader: &mut (impl AsyncRead + Unpin)) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        // 独立分区服务没有玩家的维度记录，只托管主维度的生物。
        let scope = crate::dimension::DimScope::read(reader).await?;
        ensure!(scope.dim.is_main(), crate::RequestError::Rejected);
        let body = Self::read_body(reader, self.cfg.max_chunks).await?;
        self.handle(&ticket, &body)
    }

    /// 票据之后的有界请求体。独立分区服务与实时服共享相同的读取和解码路径。
    pub(crate) async fn read_body(
        reader: &mut (impl AsyncRead + Unpin),
        limit: usize,
    ) -> Result<Vec<u8>> {
        let have_table = reader.read_u32_le().await?;
        let n = reader.read_u16_le().await? as usize;
        ensure!(n <= limit.min(msg::MAX_REQUEST_CHUNKS), "too many chunks");
        let mut body = have_table.to_le_bytes().to_vec();
        body.extend((n as u16).to_le_bytes());
        body.resize(6 + n * 48, 0);
        reader.read_exact(&mut body[6..]).await?;
        Ok(body)
    }

    /// 实时宿主已验证票据。逐项重新取得当前授权代次，不能沿用上次请求的可见范围。
    pub(crate) fn handle_visible(
        &self,
        player: PlayerId,
        body: &[u8],
        subscription: impl Fn(ChunkPos) -> Option<u64>,
    ) -> Result<Vec<u8>> {
        // 宿主的订阅代次不在本服务的订阅表里。拒绝只作废请求所持的代次：客户端据此
        // 清理该订阅，较旧请求的拒绝由客户端按（代次、服务端序号）排除。
        let held: &dyn Fn(&msg::Item) -> u64 = &|item| item.sub_epoch;
        self.reply_at(
            player,
            body,
            self.now_ms(),
            |_, item| match subscription(item.chunk) {
                Some(sub) if item.sub_epoch == 0 || item.sub_epoch == sub => Access::Granted(sub),
                Some(_) => Access::Stale,
                None => Access::NoAccess,
            },
            Some(held),
        )
    }
}
