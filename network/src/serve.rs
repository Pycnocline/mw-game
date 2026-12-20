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
        || tag == crate::sync::PARTITION_REQUEST
        || tag == crate::authority::CMD_REQUEST
        || tag == crate::authority::ROSTER_REQUEST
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
        if &message == crate::sync::PARTITION_REQUEST {
            return self
                .partition
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("partitioned actor sync disabled"))?
                .respond(reader)
                .await
                .map(Reply::Owned);
        }
        if &message == crate::sync::ACTOR_REQUEST {
            // 已挂载分区服务时，即使宿主还挂着内部测试服务也不能退回全世界流。
            if self.partition.is_some() {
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
        if &message == crate::authority::CMD_REQUEST {
            return self
                .authority
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("authority commands disabled"))?
                .respond(reader)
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
    }
}
