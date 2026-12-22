//! 成批取区块：一次请求里逐块鉴权、等待载入、取场景，合成一个压缩回复。只读，重发无害。
use super::super::AuthorityService;
use crate::sync::{batch, SyncService};
use crate::RequestError;
use anyhow::Result;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt};

/// 一批里等地形载入的总时间。到点还没好的按忙回复，客户端下一批再要。
const LOAD_WAIT: Duration = Duration::from_millis(1500);

impl AuthorityService {
    pub(crate) async fn respond_batch(
        self: &Arc<Self>,
        reader: &mut (impl AsyncRead + Unpin),
        sync: Arc<SyncService>,
    ) -> Result<Vec<u8>> {
        let mut ticket = [0; 32];
        reader.read_exact(&mut ticket).await?;
        let scope = crate::dimension::DimScope::read(reader).await?;
        let batch::Ask {
            known,
            defer,
            wanted,
        } = batch::Ask::read(reader).await?;
        let (player, _) = self
            .grants
            .authorize_any(&ticket)
            .ok_or(RequestError::Rejected)?;
        self.dims
            .admit(player, &scope)
            .map_err(|rejection| anyhow::Error::from(rejection.status()))?;
        let deadline = tokio::time::Instant::now() + LOAD_WAIT;
        let loads: Vec<_> = wanted
            .iter()
            .map(|&(p, _)| {
                let (service, dim) = (self.clone(), scope.dim.clone());
                tokio::spawn(async move {
                    let load = service.prepare_chunk_in(ticket, dim, p);
                    match tokio::time::timeout_at(deadline, load).await {
                        Ok(done) => {
                            done.map_err(|e| RequestError::of(&e).unwrap_or(RequestError::Rejected))
                        }
                        Err(_) => Err(RequestError::Busy),
                    }
                })
            })
            .collect();
        let mut items = Vec::with_capacity(wanted.len());
        for ((pos, base), load) in wanted.into_iter().zip(loads) {
            let item = match load.await? {
                Ok(()) => sync
                    .snapshot(&ticket, pos, base.unwrap_or_default())
                    .ok_or(RequestError::Rejected),
                Err(e) => Err(e),
            };
            items.push(item);
        }
        Ok(tokio::task::spawn_blocking(move || batch::encode_reply(&items, &known, defer)).await?)
    }
}
