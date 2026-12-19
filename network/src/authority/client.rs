//! 无图形实时联机客户端库：封装安全握手、场景同步与幂等命令提交。

use super::command::{AuthorityCommand, CommandReceipt, CMD_REQUEST};
use super::roster::{RosterSnapshot, MAX_ROSTER_PLAYERS, ROSTER_REQUEST};
use crate::{
    client::{connect, Channel},
    snapshot::Transfer,
    sync::{Client as SceneClient, View},
    trust::Trust,
    Mode, Transport, DEADLINE,
};
use anyhow::{anyhow, ensure, Context, Result};
use mw_session::{OpId, Outbox};
use mw_world::{BlockRegistry, ChunkPos};
use std::net::SocketAddr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::timeout;

/// 无图形的实时权威服务端连接客户端。票据仅在内存中持有，不打印或落盘。
pub struct LiveClient {
    addr: SocketAddr,
    trust: Trust,
    ticket: [u8; 32],
    outbox: Outbox,
}

impl LiveClient {
    /// 构造连接至指定服务端地址、信任策略与玩家票据的客户端。
    pub fn new(addr: SocketAddr, trust: Trust, ticket: [u8; 32]) -> Self {
        Self {
            addr,
            trust,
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
        let client = SceneClient::new(self.addr, self.trust.clone(), self.ticket);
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
        let channel = connect(self.addr, mode, self.trust.clone()).await?;
        let (transport, reply) = timeout(DEADLINE, async {
            let mut buf = [0u8; 28];
            match channel {
                Channel::Quic(conn) => {
                    let (mut send, mut recv) = conn.open_bi().await?;
                    send.write_all(&req).await?;
                    send.finish()?;
                    recv.read_exact(&mut buf).await?;
                    Ok::<_, anyhow::Error>((Transport::Quic, buf))
                }
                Channel::Tcp(mut stream) => {
                    stream.write_all(&req).await?;
                    stream.flush().await?;
                    stream.read_exact(&mut buf).await?;
                    Ok((Transport::Tcp, buf))
                }
            }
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
        let channel = connect(self.addr, mode, self.trust.clone()).await?;
        let (transport, data) = timeout(DEADLINE, async {
            match channel {
                Channel::Quic(conn) => {
                    let (mut send, mut recv) = conn.open_bi().await?;
                    send.write_all(&req).await?;
                    send.finish()?;
                    Ok::<_, anyhow::Error>((Transport::Quic, read_roster(&mut recv).await?))
                }
                Channel::Tcp(mut stream) => {
                    stream.write_all(&req).await?;
                    stream.flush().await?;
                    Ok((Transport::Tcp, read_roster(&mut stream).await?))
                }
            }
        })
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
        let (transport, receipt) = self.submit_command(mode, op, &cmd).await?;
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
