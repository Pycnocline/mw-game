//! 客户端的容器内容查询（`MWB1`），与背包查询分文件以控制规模。

use super::chest_query::{encode_pos, ChestSnapshot, CHEST_REQUEST};
use super::client::LiveClient;
use crate::{limits::REQUEST_DEADLINE, Mode, Transport};
use anyhow::{Context, Result};
use tokio::time::timeout;

impl LiveClient {
    /// 取回某世界坐标处容器的权威内容与修订。坐标须落在自己已授权的区块内，否则被拒。
    ///
    /// 内容字节是 `chests` v3 编码，由持有物品表的调用方经 `Containers::decode` 解码；
    /// 修订可直接用作 `Container` 命令的 `expect_rev`。
    pub async fn fetch_container(
        &self,
        mode: Mode,
        pos: [i32; 3],
    ) -> Result<(Transport, ChestSnapshot)> {
        let mut req = Vec::with_capacity(CHEST_REQUEST.len() + 44);
        req.extend_from_slice(CHEST_REQUEST);
        req.extend_from_slice(&self.ticket);
        req.extend_from_slice(&encode_pos(pos));
        let (transport, mut reply) = self.session.request(mode, &req).await?;
        let snapshot = timeout(REQUEST_DEADLINE, ChestSnapshot::read_from(&mut reply))
            .await
            .context("container request timed out")??;
        Ok((transport, snapshot))
    }
}
