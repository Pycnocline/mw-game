//! 客户端的变化通知请求。
use super::{News, Seen, NEWS_REQUEST};
use crate::authority::LiveClient;
use crate::{limits::REQUEST_DEADLINE, Mode};
use anyhow::{Context, Result};
use tokio::time::timeout;

impl LiveClient {
    /// 等到有和 `seen` 不一样的状态，或服务端扣到期限回空的。
    pub async fn wait_news(&self, mode: Mode, seen: &Seen) -> Result<News> {
        let mut req = NEWS_REQUEST.to_vec();
        req.extend_from_slice(&self.ticket);
        req.extend_from_slice(&seen.encode());
        let (_, mut reply) = self.session.request(mode, &req).await?;
        timeout(REQUEST_DEADLINE, News::read_from(&mut reply))
            .await
            .context("news request timed out")?
    }
}
