//! 网络线程侧的生物与环境请求入口：校验票据与维度后递交模拟线程。
use super::{wire, Query};
use crate::authority::state::SimRequest;
use crate::authority::AuthorityService;
use crate::sync::PartitionService;
use anyhow::{ensure, Context, Result};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    sync::oneshot,
};

impl AuthorityService {
    pub(crate) async fn respond_wildlife(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let (ticket, player) = self.wildlife_ticket(reader).await?;
        let scope = crate::dimension::DimScope::read(reader).await?;
        let body = PartitionService::read_body(reader, wire::LIMIT).await?;
        ensure!(reader.read(&mut [0]).await? == 0, "trailing actor request");
        // 维度不符或代次过期的请求不进入模拟线程队列；入队后的切换由模拟线程再判一次。
        self.dims
            .admit(player, &scope)
            .map_err(|rejection| anyhow::Error::from(rejection.status()))?;
        let scope = Some(scope);
        self.wildlife_query(Query {
            ticket,
            body,
            scope,
        })
        .await
    }

    pub(crate) async fn respond_environment(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let (ticket, _) = self.wildlife_ticket(reader).await?;
        // 尾部一个 `V` 是问村庄，`H` 是问可见生物的受伤序号，`D` 是问近期击杀；什么都不带是问环境。
        let mut body = Vec::new();
        reader.take(2).read_to_end(&mut body).await?;
        ensure!(
            body.is_empty() || body == b"V" || body == b"H" || body == b"D",
            "trailing environment request"
        );
        // 两者都是全局的（共用一个游戏时钟），不带维度作用域。
        self.wildlife_query(Query {
            ticket,
            body,
            scope: None,
        })
        .await
    }

    async fn wildlife_ticket(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<([u8; 32], mw_session::PlayerId)> {
        let mut ticket = [0; 32];
        reader.read_exact(&mut ticket).await?;
        let (player, _) = self
            .grants
            .authorize_any(&ticket)
            .context("invalid ticket")?;
        Ok((ticket, player))
    }

    async fn wildlife_query(&self, query: Query) -> Result<Vec<u8>> {
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::Wildlife { query, reply })?;
        rx.await.context("authority stopped")?
    }
}
