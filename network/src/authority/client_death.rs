//! 客户端的死亡通知查询（`MWO1`），与背包查询分文件以控制规模。

use super::client::LiveClient;
use super::death_query::{DeathNotice, DEATH_REQUEST};
use crate::{limits::REQUEST_DEADLINE, Mode, Transport};
use anyhow::{Context, Result};
use tokio::io::AsyncReadExt;
use tokio::time::timeout;

impl LiveClient {
    /// 取回比 `after` 更新的最近一次死亡通知；没有则序号为 0。`after` 是已见过的最大死亡序号。
    pub async fn fetch_death(&self, mode: Mode, after: u64) -> Result<(Transport, DeathNotice)> {
        let (transport, notice, _) = self.fetch_status(mode, after).await?;
        Ok((transport, notice))
    }

    /// 同 [`Self::fetch_death`]，另带本玩家当前的体征与饮食文本。
    pub async fn fetch_status(
        &self,
        mode: Mode,
        after: u64,
    ) -> Result<(Transport, DeathNotice, String)> {
        let mut req = Vec::with_capacity(DEATH_REQUEST.len() + 40);
        req.extend_from_slice(DEATH_REQUEST);
        req.extend_from_slice(&self.ticket);
        req.extend_from_slice(&after.to_le_bytes());
        let (transport, mut reply) = self.session.request(mode, &req).await?;
        let read = async {
            let notice = DeathNotice::read_from(&mut reply).await?;
            let mut len = [0u8; 2];
            reply.read_exact(&mut len).await?;
            let mut text = vec![0u8; usize::from(u16::from_le_bytes(len))];
            reply.read_exact(&mut text).await?;
            anyhow::Ok((notice, String::from_utf8(text)?))
        };
        let (notice, status) = timeout(REQUEST_DEADLINE, read)
            .await
            .context("death notice request timed out")??;
        Ok((transport, notice, status))
    }
}
