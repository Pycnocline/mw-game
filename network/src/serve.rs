//! 请求分发：把一个已读入的请求交给对应的服务。QUIC 与 TCP 共用。
use crate::{
    snapshot::{self, Source},
    REQUEST, RESPONSE,
};
use anyhow::{ensure, Result};
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncReadExt};

#[derive(Default)]
pub(crate) struct Handlers {
    pub(crate) snapshots: Option<Source>,
    pub(crate) sync: Option<Arc<crate::sync::SyncService>>,
    pub(crate) actors: Option<Arc<crate::sync::ActorSyncService>>,
    pub(crate) partition: Option<Arc<crate::sync::PartitionService>>,
    pub(crate) authority: Option<Arc<crate::authority::AuthorityService>>,
}

/// 带票据的请求把 32 字节票据放在 4 字节标记之后。其余请求视为未鉴权。
pub(crate) fn ticket_of(request: &[u8]) -> Option<[u8; 32]> {
    let tag = request.get(..4)?;
    let carries = tag == crate::sync::REQUEST
        || tag == crate::sync::ACTOR_REQUEST
        || tag == crate::sync::batch::BATCH_REQUEST
        || tag == crate::authority::INTEREST_REQUEST
        || tag == crate::authority::SPAWN_REQUEST
        || tag == crate::authority::QUERY_REQUEST
        || tag == crate::authority::PRESENCE_REQUEST
        || tag == crate::authority::WILDLIFE_REQUEST
        || tag == crate::sync::PARTITION_REQUEST
        || tag == crate::authority::CMD_REQUEST
        || tag == crate::authority::ROSTER_REQUEST
        || tag == crate::authority::INV_REQUEST
        || tag == crate::authority::CHEST_REQUEST
        || tag == crate::authority::FACTORY_REQUEST
        || tag == crate::authority::VAULT_REQUEST
        || tag == crate::authority::CARGO_REQUEST
        || tag == crate::authority::DECKS_REQUEST
        || tag == crate::authority::VEHICLE_REQUEST
        || tag == crate::authority::HELM_REQUEST
        || tag == crate::authority::MOTION_REQUEST
        || tag == crate::authority::DEATH_REQUEST
        || tag == crate::authority::news::NEWS_REQUEST
        || tag == crate::authority::REQUIREMENTS_REQUEST
        || tag == crate::authority::CHAT_SEND_REQUEST
        || tag == crate::authority::CHAT_POLL_REQUEST
        || tag == crate::authority::SERVER_CMD_REQUEST;
    carries
        .then(|| request.get(4..36)?.try_into().ok())
        .flatten()
}

/// 会被扣着等变化的请求。
pub(crate) fn is_parked(request: &[u8]) -> bool {
    request.starts_with(crate::authority::news::NEWS_REQUEST)
}

/// 不超过这么多字节的成批区块回复和其他小回复一起先发。
const SMALL_BATCH: usize = 2048;

/// 场景回复由发送方持有原始快照，其他请求沿用已有的独占缓冲。
pub(crate) enum Reply {
    Owned(Vec<u8>),
    Scene(crate::sync::SceneReply),
    /// 大块下载：QUIC 上排在其他回复之后发，不挡操作的回执。
    Bulk(Vec<u8>),
}

impl Reply {
    pub(crate) fn as_slice(&self) -> &[u8] {
        match self {
            Self::Owned(bytes) | Self::Bulk(bytes) => bytes,
            Self::Scene(reply) => &reply.bytes,
        }
    }

    /// 取出回复体；场景回复与服务端缓存共享，只能复制一份。
    pub(crate) fn into_vec(self) -> Vec<u8> {
        match self {
            Self::Owned(bytes) | Self::Bulk(bytes) => bytes,
            Self::Scene(reply) => reply.bytes.to_vec(),
        }
    }
}

impl Handlers {
    /// 只由一个实时权威服务作答的分发器。
    pub(crate) fn of_authority(service: Arc<crate::authority::AuthorityService>) -> Self {
        Self {
            sync: Some(Arc::new(service.sync_service())),
            authority: Some(service),
            ..Self::default()
        }
    }

    pub(crate) async fn reply(&self, reader: &mut (impl AsyncRead + Unpin)) -> Result<Reply> {
        let mut message = [0u8; REQUEST.len()];
        reader.read_exact(&mut message).await?;
        if &message == REQUEST {
            return Ok(Reply::Owned(RESPONSE.to_vec()));
        }
        if &message == crate::sync::REQUEST {
            return self
                .sync
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("player sync disabled"))?
                .respond(reader)
                .await
                .map(Reply::Scene);
        }
        if &message == crate::authority::WILDLIFE_REQUEST {
            return self
                .authority
                .as_ref()
                .ok_or(crate::RequestError::Incompatible)?
                .respond_environment(reader)
                .await
                .map(Reply::Owned);
        }
        if &message == crate::sync::PARTITION_REQUEST {
            // 宿主显式挂载的分区服务优先；否则由实时权威服按自身授权提供生物同步。
            if let Some(partition) = &self.partition {
                return partition.respond(reader).await.map(Reply::Owned);
            }
            return self
                .authority
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("partitioned actor sync disabled"))?
                .respond_wildlife(reader)
                .await
                .map(Reply::Owned);
        }
        if &message == crate::sync::ACTOR_REQUEST {
            // 实时权威服或已挂载分区服务时，都不能退回全世界的 `MWA1` 流（仅内部测试服务单独挂载时可用）。
            if self.authority.is_some() || self.partition.is_some() {
                return Err(crate::RequestError::Incompatible.into());
            }
            return self
                .actors
                .as_ref()
                .ok_or_else(|| anyhow::Error::new(crate::RequestError::Incompatible))?
                .respond(reader)
                .await
                .map(Reply::Owned);
        }
        if &message == crate::sync::batch::BATCH_REQUEST {
            let (Some(authority), Some(sync)) = (&self.authority, &self.sync) else {
                anyhow::bail!("terrain disabled");
            };
            let bytes = authority.respond_batch(reader, sync.clone()).await?;
            // 改完一块马上重取的回复很小，不该排在远处地形后面。
            return Ok(if bytes.len() > SMALL_BATCH {
                Reply::Bulk(bytes)
            } else {
                Reply::Owned(bytes)
            });
        }
        if &message == crate::authority::INTEREST_REQUEST {
            return self
                .authority
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("terrain disabled"))?
                .respond_interest(reader)
                .await
                .map(Reply::Owned);
        }
        if &message == crate::authority::SPAWN_REQUEST
            || &message == crate::authority::QUERY_REQUEST
        {
            return self
                .authority
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("authority disabled"))?
                .respond_read(&message, reader, self.sync.as_deref())
                .await
                .map(Reply::Owned);
        }
        if &message == crate::authority::PRESENCE_REQUEST {
            return self
                .authority
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("presence disabled"))?
                .respond_presence(reader)
                .await
                .map(Reply::Owned);
        }
        if let Some(reply) = self.command(&message, reader).await? {
            return Ok(Reply::Owned(reply));
        }
        ensure!(&message == snapshot::REQUEST, "unknown request");
        let source = self
            .snapshots
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("snapshots disabled"))?;
        let mut fields = [0; 12 + 32];
        reader.read_exact(&mut fields).await?;
        snapshot::response(source, &fields).map(Reply::Owned)
    }

    /// 只由实时权威服答的请求，一种一行；不是这类请求返回 `None`。
    async fn command(
        &self,
        tag: &[u8; 4],
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Option<Vec<u8>>> {
        use crate::authority as a;
        let live = || {
            let live = self.authority.as_ref();
            live.ok_or_else(|| anyhow::anyhow!("authority commands disabled"))
        };
        let reply = match tag {
            a::ACCOUNT_REQUEST => live()?.respond_account(reader).await?,
            a::BUILD_REQUEST => a::BUILD.as_bytes().to_vec(),
            a::CMD_REQUEST => live()?.respond(reader).await?,
            a::ROSTER_REQUEST => live()?.respond_roster(reader).await?,
            a::INV_REQUEST => live()?.respond_inv(reader).await?,
            a::CHEST_REQUEST => live()?.respond_chest(reader).await?,
            a::FACTORY_REQUEST => live()?.respond_factory(reader).await?,
            a::VAULT_REQUEST => live()?.respond_vault(reader).await?,
            a::CARGO_REQUEST => live()?.respond_cargo(reader).await?,
            a::DECKS_REQUEST => live()?.respond_decks(reader).await?,
            a::VEHICLE_REQUEST => live()?.respond_vehicles(reader).await?,
            a::HELM_REQUEST => live()?.respond_helm(reader).await?,
            a::MOTION_REQUEST => live()?.respond_motion(reader).await?,
            a::DEATH_REQUEST => live()?.respond_death(reader).await?,
            a::news::NEWS_REQUEST => live()?.respond_news(reader).await?,
            a::REQUIREMENTS_REQUEST => live()?.respond_requirements(reader).await?,
            a::CHAT_SEND_REQUEST => live()?.respond_chat_send(reader).await?,
            a::CHAT_POLL_REQUEST => live()?.respond_chat_poll(reader).await?,
            a::SERVER_CMD_REQUEST => live()?.respond_server_cmd(reader).await?,
            _ => return Ok(None),
        };
        Ok(Some(reply))
    }
}

/// 等到关机信号。即使信号在订阅之前已发出也会立即返回（`changed()` 会漏掉这种情况）。
pub(crate) async fn shutdown(stop: &mut tokio::sync::watch::Receiver<bool>) {
    let _ = stop.wait_for(|stopped| *stopped).await;
}

/// 等到连接不再收取新请求：关机信号之后再过 `linger`。
///
/// 信号一到就停止读取会丢掉已经发出、但还在路上或尚未被读到的请求。
pub(crate) async fn intake_closed(
    stop: &mut tokio::sync::watch::Receiver<bool>,
    linger: std::time::Duration,
) {
    shutdown(stop).await;
    tokio::time::sleep(linger).await;
}

#[cfg(test)]
mod tests;
