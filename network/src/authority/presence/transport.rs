//! 复用已认证的双传输通道。请求和回复各携带一帧，读至结束以拒收尾随字节。
use super::{Query, PRESENCE_REQUEST};
use crate::{
    authority::{state::SimRequest, AuthorityService, LiveClient, PlayerMove, Presence},
    dimension::DimScope,
    limits::REQUEST_DEADLINE,
    Mode, Transport,
};
use anyhow::{anyhow, ensure, Context, Result};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    sync::oneshot,
    time::timeout,
};

impl AuthorityService {
    pub(crate) async fn respond_presence(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let (player, _) = self
            .grants
            .authorize_any(&ticket)
            .context("presence access denied")?;
        let scope = DimScope::read(reader).await?;
        // 维度不符或代次过期的位姿既不读也不写：不进入模拟线程队列。
        self.dims
            .admit(player, &scope)
            .map_err(|rejection| anyhow::Error::from(rejection.status()))?;
        let mut bytes = Vec::new();
        reader.take(65).read_to_end(&mut bytes).await?;
        let input =
            PlayerMove::open(&bytes).map_err(|e| anyhow!("invalid movement frame: {e:?}"))?;
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::Presence(Query {
            ticket,
            scope,
            input,
            reply,
        }))?;
        rx.await
            .context("authority stopped")??
            .seal()
            .map_err(|e| anyhow!("invalid presence frame: {e:?}"))
    }
}

impl LiveClient {
    /// 以空请求获取租约，然后用同一租约轮询视野、更新位姿或主动离开。
    pub async fn update_presence(
        &self,
        mode: Mode,
        input: PlayerMove,
    ) -> Result<(Transport, Presence)> {
        let scope = self.scope();
        let mut req = PRESENCE_REQUEST.to_vec();
        req.extend(self.ticket);
        scope.encode_into(&mut req);
        req.extend(
            input
                .seal()
                .map_err(|e| anyhow!("invalid movement frame: {e:?}"))?,
        );
        let (transport, reply) = self.session.request(mode, &req).await?;
        let mut bytes = Vec::new();
        timeout(
            REQUEST_DEADLINE,
            reply.take(32 * 1024 + 1).read_to_end(&mut bytes),
        )
        .await
        .context("presence timed out")??;
        ensure!(bytes.len() <= 32 * 1024, "presence frame too large");
        // 回复属于发出时的维度；玩家已切走时丢弃，不让旧维度的可见集合进入新维度。
        self.ensure_current(&scope)?;
        let snapshot =
            Presence::open(&bytes).map_err(|e| anyhow!("invalid presence frame: {e:?}"))?;
        ensure!(
            snapshot.sequence == input.sequence
                && (input.lease == 0 || snapshot.lease == input.lease),
            "stale presence"
        );
        Ok((transport, snapshot))
    }
}
