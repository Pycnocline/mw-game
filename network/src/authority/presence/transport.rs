//! 复用已认证的双传输通道。请求和回复各携带一帧，读至结束以拒收尾随字节。
use super::{Query, Report, PRESENCE_REQUEST};
use crate::{
    authority::{
        state::SimRequest, AuthorityService, LiveClient, PlayerMove, PlayerPath, Presence,
    },
    dimension::DimScope,
    limits::{MAX_REQUEST, REQUEST_DEADLINE},
    Mode, Transport,
};
use anyhow::{anyhow, ensure, Context, Result};
use mw_wire::{Kind, MoveMeta};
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
        reader
            .take(MAX_REQUEST as u64)
            .read_to_end(&mut bytes)
            .await?;
        let invalid = |e| anyhow!("invalid movement frame: {e:?}");
        let input = match mw_wire::open(&bytes).map_err(invalid)?.1 {
            Kind::PlayerPath => {
                let (path, meta) = PlayerPath::open_with_meta(&bytes).map_err(invalid)?;
                Report::Path(path, meta)
            }
            _ => {
                let (input, meta) = PlayerMove::open_with_meta(&bytes).map_err(invalid)?;
                Report::Point(input, meta)
            }
        };
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::Presence(Query {
            ticket,
            scope,
            input,
            reply,
        }))?;
        let (presence, meta) = rx.await.context("authority stopped")??;
        match meta {
            Some(meta) => presence.seal_with_meta(&meta),
            None => presence.seal(),
        }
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
        let frame = input
            .seal()
            .map_err(|e| anyhow!("invalid movement frame: {e:?}"))?;
        let (transport, snapshot, _) = self.exchange_point(mode, input, &frame).await?;
        Ok((transport, snapshot))
    }

    /// 携带版本化 `(dim, space, time_ms, version)` 运动元数据的位姿上报。
    pub async fn update_presence_ext(
        &self,
        mode: Mode,
        input: PlayerMove,
        meta: &MoveMeta,
    ) -> Result<(Transport, Presence, Option<MoveMeta>)> {
        let frame = input
            .seal_with_meta(meta)
            .map_err(|e| anyhow!("invalid movement frame: {e:?}"))?;
        self.exchange_point(mode, input, &frame).await
    }

    async fn exchange_point(
        &self,
        mode: Mode,
        input: PlayerMove,
        frame: &[u8],
    ) -> Result<(Transport, Presence, Option<MoveMeta>)> {
        let reply = self.exchange_presence(mode, frame).await?;
        ensure!(
            reply.1.sequence == input.sequence
                && (input.lease == 0 || reply.1.lease == input.lease),
            "stale presence"
        );
        Ok(reply)
    }

    /// 报上走过的一段路。回复里的 `sequence` 是最后采纳的那一步，可能早于这段路的末尾。
    pub async fn report_path(
        &self,
        mode: Mode,
        path: &PlayerPath,
    ) -> Result<(Transport, Presence)> {
        let frame = path
            .seal()
            .map_err(|e| anyhow!("invalid path frame: {e:?}"))?;
        let (transport, snapshot, _) = self.exchange_presence(mode, &frame).await?;
        ensure!(snapshot.lease == path.lease, "stale presence");
        Ok((transport, snapshot))
    }

    /// 携带版本化 [`MoveMeta`] 的路径上报；回复同时带回服务端权威运动元数据。
    pub async fn report_path_ext(
        &self,
        mode: Mode,
        path: &PlayerPath,
        meta: &MoveMeta,
    ) -> Result<(Transport, Presence, Option<MoveMeta>)> {
        let frame = path
            .seal_with_meta(meta)
            .map_err(|e| anyhow!("invalid path frame: {e:?}"))?;
        let reply = self.exchange_presence(mode, &frame).await?;
        ensure!(reply.1.lease == path.lease, "stale presence");
        Ok(reply)
    }

    async fn exchange_presence(
        &self,
        mode: Mode,
        frame: &[u8],
    ) -> Result<(Transport, Presence, Option<MoveMeta>)> {
        let scope = self.scope();
        let mut req = PRESENCE_REQUEST.to_vec();
        req.extend(self.ticket);
        scope.encode_into(&mut req);
        req.extend(frame);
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
        let (snapshot, meta) = Presence::open_with_meta(&bytes)
            .map_err(|e| anyhow!("invalid presence frame: {e:?}"))?;
        Ok((transport, snapshot, meta))
    }
}
