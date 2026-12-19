//! 无图形实时联机客户端库：封装安全握手、场景同步与幂等命令提交。

use super::command::{AuthorityCommand, CommandReceipt, CMD_REQUEST};
use super::roster::{RosterSnapshot, MAX_ROSTER_PLAYERS, ROSTER_REQUEST};
use crate::{
    limits::REQUEST_DEADLINE,
    session::Session,
    snapshot::Transfer,
    sync::{Client as SceneClient, View},
    trust::Trust,
    Mode, RequestError, Transport,
};
use anyhow::{anyhow, ensure, Context, Result};
use mw_session::{OpId, Outbox};
use mw_world::{BlockRegistry, ChunkPos};
use std::{net::SocketAddr, sync::Arc};
use tokio::io::AsyncReadExt;
use tokio::time::timeout;

/// 无图形的实时权威服务端连接客户端。票据仅在内存中持有，不打印或落盘。
pub struct LiveClient {
    session: Arc<Session>,
    ticket: [u8; 32],
    outbox: Outbox,
}

impl LiveClient {
    /// 构造连接至指定服务端地址、信任策略与玩家票据的客户端。
    pub fn new(addr: SocketAddr, trust: Trust, ticket: [u8; 32]) -> Self {
        Self {
            session: Arc::new(Session::new(addr, trust)),
            ticket,
            outbox: Outbox::new(),
        }
    }

    /// 同步一个授权区块及其可见实体；传入 `local_items` 时按本地物品顺序重映射掉落物。
    pub async fn fetch_scene(
        &self,
        mode: Mode,
        op: OpId,
        pos: ChunkPos,
        base: Option<&View>,
        blocks: &dyn BlockRegistry,
        local_items: Option<&[String]>,
    ) -> Result<(Transport, Transfer, View)> {
        let client = SceneClient::with_session(self.session.clone(), self.ticket);
        match local_items {
            Some(items) => {
                client
                    .fetch_with_items(mode, op, pos, base, blocks, items)
                    .await
            }
            None => client.fetch(mode, op, pos, base, blocks).await,
        }
    }

    /// 使用显式 `OpId` 提交一条权威命令；相同 `OpId` 与载荷可跨 QUIC/TCP 安全重试。
    pub async fn submit_command(
        &self,
        mode: Mode,
        op: OpId,
        cmd: &AuthorityCommand,
    ) -> Result<(Transport, CommandReceipt)> {
        ensure!(op.0 > 0, "invalid operation id");
        let body = cmd.encode()?;
        let mut req = Vec::with_capacity(CMD_REQUEST.len() + 32 + 8 + 4 + body.len());
        req.extend_from_slice(CMD_REQUEST);
        req.extend_from_slice(&self.ticket);
        req.extend_from_slice(&op.0.to_le_bytes());
        req.extend_from_slice(&(body.len() as u32).to_le_bytes());
        req.extend_from_slice(&body);
        let (transport, mut reply) = self.session.request(mode, &req).await?;
        let reply = timeout(REQUEST_DEADLINE, async {
            let mut buf = [0u8; 28];
            reply.read_exact(&mut buf).await?;
            Ok::<_, anyhow::Error>(buf)
        })
        .await
        .context("authority command timed out")??;
        let receipt = CommandReceipt::decode(&reply)?;
        Ok((transport, receipt))
    }

    /// 查询当前在线授权玩家列表与服务端发布修订号。
    pub async fn fetch_roster(&self, mode: Mode) -> Result<(Transport, RosterSnapshot)> {
        let mut req = Vec::with_capacity(ROSTER_REQUEST.len() + 32);
        req.extend_from_slice(ROSTER_REQUEST);
        req.extend_from_slice(&self.ticket);
        let (transport, mut reply) = self.session.request(mode, &req).await?;
        let data = timeout(REQUEST_DEADLINE, read_roster(&mut reply))
            .await
            .context("roster request timed out")??;
        Ok((transport, RosterSnapshot::decode(&data)?))
    }

    /// 通过内置 `Outbox` 分配新 `OpId` 并提交放置方块命令，成功后自动确认回执。
    pub async fn place_block(
        &mut self,
        mode: Mode,
        pos: [i32; 3],
        block: impl Into<String>,
    ) -> Result<(Transport, OpId, CommandReceipt)> {
        let cmd = AuthorityCommand::PlaceBlock {
            pos,
            block: block.into(),
        };
        let encoded = cmd.encode()?;
        let (op, _) = self
            .outbox
            .submit(encoded)
            .map_err(|e| anyhow!("outbox rejected {e:?}"))?;
        let result = self.submit_command(mode, op, &cmd).await;
        if let Err(err) = &result {
            // 退役的命令只能核对权威状态，不再留在可重试队列中。
            if RequestError::of(err) == Some(RequestError::ResyncRequired) {
                self.outbox.on_result(op);
            }
        }
        let (transport, receipt) = result?;
        self.outbox.on_result(op);
        Ok((transport, op, receipt))
    }
}

async fn read_roster(reader: &mut (impl tokio::io::AsyncRead + Unpin)) -> Result<Vec<u8>> {
    let mut header = [0u8; 12];
    reader.read_exact(&mut header).await?;
    let count = u32::from_le_bytes(header[8..12].try_into()?) as usize;
    ensure!(count <= MAX_ROSTER_PLAYERS, "roster count too large");
    let mut body = vec![0u8; 12 + count * 8];
    body[..12].copy_from_slice(&header);
    reader.read_exact(&mut body[12..]).await?;
    Ok(body)
}
