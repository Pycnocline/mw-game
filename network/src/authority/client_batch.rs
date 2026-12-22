//! 成批取区块的客户端一侧：一个来回带回一批，逐块给结果。
use super::LiveClient;
use crate::snapshot::Transfer;
use crate::sync::{batch, Tables, View};
use crate::{limits::REQUEST_DEADLINE, Mode};
use anyhow::{ensure, Context, Result};
use mw_world::{BlockRegistry, ChunkPos};
use std::sync::Arc;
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
        let known = self.tables.list();
        // 一份名称表都没有时，只让一批把它带回来。
        let first = known.is_empty().then(|| self.tables.claim_first());
        let ask = batch::Ask {
            known: known.iter().map(|t| t.digest()).collect(),
            defer: matches!(first, Some(None)),
            wanted: wanted
                .iter()
                .map(|(p, base)| (*p, base.map(View::tag)))
                .collect(),
        };
        let req = ask.encode(&self.ticket, &scope);
        let (_, reply) = self.session.request(mode, &req).await?;
        let limit = batch::MAX_BATCH_RAW as u64 + 1024;
        let mut body = Vec::new();
        timeout(REQUEST_DEADLINE, reply.take(limit).read_to_end(&mut body))
            .await
            .context("chunk batch timed out")??;
        self.ensure_current(&scope)?;
        let reply = batch::Reply::open(&body, wanted.len())?;
        let mut tables = Vec::with_capacity(reply.heads.len());
        for (digest, frames) in &reply.heads {
            tables.push(match frames {
                Some(range) => {
                    let fresh = Arc::new(Tables::parse(*digest, reply.bytes(range))?);
                    self.tables.insert(fresh.clone());
                    Some(fresh)
                }
                None => match known.iter().find(|t| t.digest() == *digest) {
                    Some(have) => Some(have.clone()),
                    None => self.tables_from_first(digest).await,
                },
            });
        }
        drop(first);
        Ok(reply.decode(wanted, &tables, blocks))
    }

    /// 等同时发出的那一批把名称表带回来；它失败了就没有，用到的区块稍后重取。
    async fn tables_from_first(&self, digest: &[u8; 32]) -> Option<Arc<Tables>> {
        if self.tables.find(digest).is_none() {
            let _ = timeout(REQUEST_DEADLINE, self.tables.wait_first()).await;
        }
        self.tables.find(digest)
    }
}
