//! 成批取区块的客户端一侧：一个来回带回一批，逐块给结果。
use super::LiveClient;
use crate::snapshot::Transfer;
use crate::sync::{batch, decode_scene, View};
use crate::{limits::REQUEST_DEADLINE, Mode};
use anyhow::{ensure, Context, Result};
use mw_world::{BlockRegistry, ChunkPos};
use tokio::io::AsyncReadExt;
use tokio::time::timeout;

impl LiveClient {
    /// 一次取最多 [`crate::sync::MAX_BATCH`] 个区块；给了旧视图的那块只回差量或“没变”。
    /// 结果顺序同请求；某一块失败不影响别的。服务端会顺带载入还没载入的地形。
    pub async fn fetch_chunks(
        &self,
        mode: Mode,
        wanted: &[(ChunkPos, Option<&View>)],
        blocks: &dyn BlockRegistry,
    ) -> Result<Vec<Result<(Transfer, View)>>> {
        ensure!(
            (1..=batch::MAX_BATCH).contains(&wanted.len()),
            "bad batch size"
        );
        let scope = self.scope();
        let asked: Vec<_> = wanted
            .iter()
            .map(|(p, base)| (*p, base.map_or(batch::NO_BASE, View::tag)))
            .collect();
        let req = batch::encode_request(&self.ticket, &scope, &asked);
        let (_, reply) = self.session.request(mode, &req).await?;
        let limit = batch::MAX_BATCH_RAW as u64 + 1024;
        let mut body = Vec::new();
        timeout(REQUEST_DEADLINE, reply.take(limit).read_to_end(&mut body))
            .await
            .context("chunk batch timed out")??;
        self.ensure_current(&scope)?;
        let items = batch::decode_reply(&body, wanted.len())?;
        Ok(items
            .into_iter()
            .zip(wanted)
            .map(|(item, &(pos, base))| {
                let bytes = item.map_err(anyhow::Error::from)?;
                decode_scene(&bytes, pos, base, blocks)
            })
            .collect())
    }
}
