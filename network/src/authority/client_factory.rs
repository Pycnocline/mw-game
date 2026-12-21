//! 客户端的机器窗口查询（`MWF1`），与容器查询分文件以控制规模。

use super::client::LiveClient;
use super::factory_query::{request_bytes, MachineSnapshot};
use crate::{limits::REQUEST_DEADLINE, Mode, Transport};
use anyhow::{Context, Result};
use tokio::time::timeout;

impl LiveClient {
    /// 取回某世界坐标处机器窗口的权威内容与工厂域修订。坐标须落在自己已授权的区块内，否则被拒。
    ///
    /// 内容字节由 `mw_factory_host::MachineWindow::decode` 解码；修订可直接用作 `Factory` 命令的 `expect_rev`。
    pub async fn fetch_machine(
        &self,
        mode: Mode,
        pos: [i32; 3],
    ) -> Result<(Transport, MachineSnapshot)> {
        let req = request_bytes(&self.ticket, pos);
        let (transport, mut reply) = self.session.request(mode, &req).await?;
        let snapshot = timeout(REQUEST_DEADLINE, MachineSnapshot::read_from(&mut reply))
            .await
            .context("machine request timed out")??;
        Ok((transport, snapshot))
    }
}
