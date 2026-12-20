//! 客户端的死亡通知查询（`MWO1`），与背包查询分文件以控制规模。

use super::client::LiveClient;
use super::death_query::{DeathNotice, DEATH_REQUEST};
use crate::{limits::REQUEST_DEADLINE, Mode, Transport};
use anyhow::{Context, Result};
use tokio::time::timeout;

impl LiveClient {
    /// 取回比 `after` 更新的最近一次死亡通知；没有则序号为 0。`after` 是已见过的最大死亡序号。
    pub async fn fetch_death(&self, mode: Mode, after: u64) -> Result<(Transport, DeathNotice)> {
        let mut req = Vec::with_capacity(DEATH_REQUEST.len() + 40);
        req.extend_from_slice(DEATH_REQUEST);
        req.extend_from_slice(&self.ticket);
        req.extend_from_slice(&after.to_le_bytes());
        let (transport, mut reply) = self.session.request(mode, &req).await?;
        let notice = timeout(REQUEST_DEADLINE, DeathNotice::read_from(&mut reply))
            .await
            .context("death notice request timed out")??;
        Ok((transport, notice))
    }
}
