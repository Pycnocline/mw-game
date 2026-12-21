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
        || tag == crate::authority::CARGO_REQUEST
        || tag == crate::authority::DEATH_REQUEST
        || tag == crate::authority::REQUIREMENTS_REQUEST
        || tag == crate::authority::CHAT_SEND_REQUEST
        || tag == crate::authority::CHAT_POLL_REQUEST
        || tag == crate::authority::SERVER_CMD_REQUEST;
    carries
        .then(|| request.get(4..36)?.try_into().ok())
        .flatten()
}

/// 场景回复由发送方持有原始快照，其他请求沿用已有的独占缓冲。
pub(crate) enum Reply {
    Owned(Vec<u8>),
    Scene(crate::sync::SceneReply),
}

impl Reply {
    pub(crate) fn as_slice(&self) -> &[u8] {
        match self {
            Self::Owned(bytes) => bytes,
            Self::Scene(reply) => &reply.bytes,
        }
    }
}

impl Handlers {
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
        if &message == crate::authority::CMD_REQUEST {
            return self
                .authority
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("authority commands disabled"))?
                .respond(reader)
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
        if &message == crate::authority::ROSTER_REQUEST {
            return self
                .authority
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("authority commands disabled"))?
                .respond_roster(reader)
                .await
                .map(Reply::Owned);
        }
        if &message == crate::authority::INV_REQUEST {
            return self
                .authority
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("authority commands disabled"))?
                .respond_inv(reader)
                .await
                .map(Reply::Owned);
        }
        if &message == crate::authority::CHEST_REQUEST {
            return self
                .authority
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("authority commands disabled"))?
                .respond_chest(reader)
                .await
                .map(Reply::Owned);
        }
        if &message == crate::authority::FACTORY_REQUEST {
            return self
                .authority
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("authority commands disabled"))?
                .respond_factory(reader)
                .await
                .map(Reply::Owned);
        }
        if &message == crate::authority::CARGO_REQUEST {
            return self
                .authority
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("authority commands disabled"))?
                .respond_cargo(reader)
                .await
                .map(Reply::Owned);
        }
        if &message == crate::authority::DEATH_REQUEST {
            return self
                .authority
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("authority commands disabled"))?
                .respond_death(reader)
                .await
                .map(Reply::Owned);
        }
        if &message == crate::authority::REQUIREMENTS_REQUEST {
            return self
                .authority
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("authority commands disabled"))?
                .respond_requirements(reader)
                .await
                .map(Reply::Owned);
        }
        if &message == crate::authority::CHAT_SEND_REQUEST {
            return self
                .authority
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("authority commands disabled"))?
                .respond_chat_send(reader)
                .await
                .map(Reply::Owned);
        }
        if &message == crate::authority::CHAT_POLL_REQUEST {
            return self
                .authority
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("authority commands disabled"))?
                .respond_chat_poll(reader)
                .await
                .map(Reply::Owned);
        }
        if &message == crate::authority::SERVER_CMD_REQUEST {
            return self
                .authority
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("authority commands disabled"))?
                .respond_server_cmd(reader)
                .await
                .map(Reply::Owned);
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
}

/// 等到关机信号。即使信号在订阅之前已发出也会立即返回（`changed()` 会漏掉这种情况）。
pub(crate) async fn shutdown(stop: &mut tokio::sync::watch::Receiver<bool>) {
    let _ = stop.wait_for(|stopped| *stopped).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_ticketed_requests_expose_a_ticket() {
        let mut scene = crate::sync::REQUEST.to_vec();
        scene.extend([5; 32]);
        assert_eq!(ticket_of(&scene), Some([5; 32]));
        assert_eq!(ticket_of(REQUEST), None);
        assert_eq!(ticket_of(&crate::sync::ACTOR_REQUEST[..]), None);
        let mut actors = crate::sync::ACTOR_REQUEST.to_vec();
        actors.extend([6; 32]);
        assert_eq!(ticket_of(&actors), Some([6; 32]), "生物同步请求带票据");
        assert_eq!(ticket_of(&scene[..20]), None);
        let tags = [
            crate::authority::INTEREST_REQUEST,
            crate::authority::SPAWN_REQUEST,
            crate::authority::QUERY_REQUEST,
            crate::authority::PRESENCE_REQUEST,
            crate::authority::WILDLIFE_REQUEST,
            crate::sync::PARTITION_REQUEST,
            crate::authority::CMD_REQUEST,
            crate::authority::ROSTER_REQUEST,
            crate::authority::INV_REQUEST,
            crate::authority::CHEST_REQUEST,
            crate::authority::FACTORY_REQUEST,
            crate::authority::CARGO_REQUEST,
            crate::authority::DEATH_REQUEST,
            crate::authority::REQUIREMENTS_REQUEST,
            crate::authority::CHAT_SEND_REQUEST,
            crate::authority::CHAT_POLL_REQUEST,
            crate::authority::SERVER_CMD_REQUEST,
        ];
        for (i, a) in tags.iter().enumerate() {
            assert!(!tags[i + 1..].contains(a), "请求标记重复：{a:?}");
        }
        for tag in tags {
            let mut request = tag.to_vec();
            request.extend([7; 32]);
            assert_eq!(ticket_of(&request), Some([7; 32]), "{tag:?}");
            assert_eq!(ticket_of(&request[..35]), None);
        }
    }
}
