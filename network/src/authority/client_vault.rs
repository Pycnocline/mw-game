//! 客户端的库网终端查询（`MWN1`）。

use super::client::LiveClient;
use super::vault_query::{request_bytes, VaultSnapshot};
use crate::{limits::REQUEST_DEADLINE, Mode, Transport};
use anyhow::{Context, Result};
use mw_vault_host::PlanAsk;
use tokio::time::timeout;

impl LiveClient {
    /// 取回某坐标处库网终端的库存与订单，`plan` 要求顺带算一份下单计划。坐标须落在自己已授权的区块内，否则被拒。
    pub async fn fetch_vault(
        &self,
        mode: Mode,
        pos: [i32; 3],
        plan: Option<&PlanAsk>,
    ) -> Result<(Transport, VaultSnapshot)> {
        let req = request_bytes(&self.ticket, pos, plan);
        let (transport, mut reply) = self.session.request(mode, &req).await?;
        let snapshot = timeout(REQUEST_DEADLINE, VaultSnapshot::read_from(&mut reply))
            .await
            .context("vault request timed out")??;
        Ok((transport, snapshot))
    }
}
