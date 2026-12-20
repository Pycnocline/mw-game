//! 无图形实时联机客户端库：封装安全握手、场景同步与幂等命令提交。

use super::chat::{
    ChatBatch, ChatKind, ChatSendAck, CHAT_POLL_REQUEST, CHAT_SEND_REQUEST, MAX_CHAT_BYTES,
    MAX_CHAT_POLL,
};
use super::command::{AuthorityCommand, CommandReceipt, CMD_REQUEST};
use super::handshake::{encode_request, HandshakeReply, MAX_HANDSHAKE_LEN};
use super::roster::{RosterSnapshot, MAX_ROSTER_PLAYERS, ROSTER_REQUEST};
use super::srv_cmd::{ServerCommandReceipt, MAX_SERVER_CMD_LEN, SERVER_CMD_REQUEST};
use crate::{
    limits::REQUEST_DEADLINE,
    session::Session,
    snapshot::Transfer,
    sync::{Client as SceneClient, View},
    trust::Trust,
    Mode, RequestError, Transport,
};
use anyhow::{anyhow, ensure, Context, Result};
use mw_runtime::{PackRequirements, ENGINE_VERSION};
use mw_session::{OpId, Outbox};
use mw_world::{BlockRegistry, ChunkPos};
use std::{net::SocketAddr, sync::Arc};
use tokio::io::AsyncReadExt;
use tokio::time::timeout;

/// 无图形的实时权威服务端连接客户端。票据仅在内存中持有，不打印或落盘。
pub struct LiveClient {
    pub(super) session: Arc<Session>,
    pub(super) ticket: [u8; 32],
    outbox: Outbox,
}

impl LiveClient {
    /// 与只读视野服务复用同一加密会话和连接池。
    pub fn session(&self) -> Arc<Session> {
        self.session.clone()
    }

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

    /// 对目标区块表达加载需求。等待主机安装后再用场景操作号读取内容。
    pub async fn prepare_chunk(&self, mode: Mode, pos: ChunkPos) -> Result<()> {
        let mut req = super::INTEREST_REQUEST.to_vec();
        req.extend(self.ticket);
        for c in [pos.x, pos.y, pos.z] {
            req.extend(c.to_le_bytes());
        }
        let (_, mut reply) = self.session.request(mode, &req).await?;
        ensure!(
            timeout(REQUEST_DEADLINE, reply.read_u8()).await?? == 1,
            "invalid terrain reply"
        );
        Ok(())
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
        .map_err(|_| RequestError::Timeout)??;
        let receipt = CommandReceipt::decode(&reply)?;
        ensure!(receipt.chunk == cmd.chunk_pos(), "wrong command target");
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

    /// 进服前发送必需玩法包清单握手请求（可选附带纯外观本地资源包标识）。
    pub async fn handshake_packs(
        &self,
        mode: Mode,
        local: &PackRequirements,
        appearance_pack: Option<&str>,
    ) -> Result<(Transport, HandshakeReply)> {
        let req = encode_request(&self.ticket, local, appearance_pack)?;
        let (transport, mut reply) = self.session.request(mode, &req).await?;
        let body = timeout(REQUEST_DEADLINE, read_handshake(&mut reply))
            .await
            .context("pack handshake timed out")??;
        Ok((transport, HandshakeReply::decode(&body)?))
    }

    /// 查询服务端权威必需玩法包清单（供客户端在进入世界前按权威清单装配）。
    pub async fn fetch_requirements(
        &self,
        mode: Mode,
        appearance_pack: Option<&str>,
    ) -> Result<(Transport, PackRequirements)> {
        let empty = PackRequirements::empty(ENGINE_VERSION);
        let (transport, reply) = self.handshake_packs(mode, &empty, appearance_pack).await?;
        Ok((transport, reply.server_requirements().clone()))
    }

    /// 发送一条聊天消息（同 `msg_id` 与正文可跨传输幂等重试）。
    pub async fn send_chat(
        &self,
        mode: Mode,
        msg_id: u64,
        kind: ChatKind,
        text: &str,
    ) -> Result<(Transport, ChatSendAck)> {
        ensure!(msg_id > 0, "invalid chat message id");
        kind.ensure_client_allowed()?;
        let body = text.as_bytes();
        ensure!(
            !body.is_empty() && body.len() <= MAX_CHAT_BYTES,
            "chat length out of range"
        );
        let mut req = Vec::with_capacity(CHAT_SEND_REQUEST.len() + 32 + 8 + 1 + 4 + body.len());
        req.extend_from_slice(CHAT_SEND_REQUEST);
        req.extend_from_slice(&self.ticket);
        req.extend_from_slice(&msg_id.to_le_bytes());
        req.push(kind as u8);
        req.extend_from_slice(&(body.len() as u32).to_le_bytes());
        req.extend_from_slice(body);
        let (transport, mut reply) = self.session.request(mode, &req).await?;
        let ack = timeout(REQUEST_DEADLINE, async {
            let mut buf = [0u8; 25];
            reply.read_exact(&mut buf).await?;
            Ok::<_, anyhow::Error>(buf)
        })
        .await
        .context("chat send timed out")??;
        Ok((transport, ChatSendAck::decode(&ack)?))
    }

    /// 拉取序号严格大于 `since_seq` 的服务端聊天广播。
    pub async fn fetch_chat(
        &self,
        mode: Mode,
        since_seq: u64,
        max_count: u32,
    ) -> Result<(Transport, ChatBatch)> {
        let cap = max_count.clamp(1, MAX_CHAT_POLL as u32);
        let mut req = Vec::with_capacity(CHAT_POLL_REQUEST.len() + 32 + 8 + 4);
        req.extend_from_slice(CHAT_POLL_REQUEST);
        req.extend_from_slice(&self.ticket);
        req.extend_from_slice(&since_seq.to_le_bytes());
        req.extend_from_slice(&cap.to_le_bytes());
        let (transport, mut reply) = self.session.request(mode, &req).await?;
        let data = timeout(REQUEST_DEADLINE, async {
            let mut out = Vec::new();
            reply.read_to_end(&mut out).await?;
            Ok::<_, anyhow::Error>(out)
        })
        .await
        .context("chat poll timed out")??;
        Ok((transport, ChatBatch::decode(&data)?))
    }

    /// 使用显式 `OpId` 提交一条服务端斜杠命令（同 `OpId` 与命令行可跨传输幂等重试）。
    pub async fn submit_server_command(
        &self,
        mode: Mode,
        op: OpId,
        line: &str,
    ) -> Result<(Transport, ServerCommandReceipt)> {
        ensure!(op.0 > 0, "invalid operation id");
        let body = line.as_bytes();
        ensure!(
            !body.is_empty() && body.len() <= MAX_SERVER_CMD_LEN,
            "command length out of range"
        );
        let mut req = Vec::with_capacity(SERVER_CMD_REQUEST.len() + 32 + 8 + 4 + body.len());
        req.extend_from_slice(SERVER_CMD_REQUEST);
        req.extend_from_slice(&self.ticket);
        req.extend_from_slice(&op.0.to_le_bytes());
        req.extend_from_slice(&(body.len() as u32).to_le_bytes());
        req.extend_from_slice(body);
        let (transport, mut reply) = self.session.request(mode, &req).await?;
        let data = timeout(REQUEST_DEADLINE, async {
            let mut out = Vec::new();
            reply.read_to_end(&mut out).await?;
            Ok::<_, anyhow::Error>(out)
        })
        .await
        .context("server command timed out")??;
        Ok((transport, ServerCommandReceipt::decode(&data)?))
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

async fn read_handshake(reader: &mut (impl tokio::io::AsyncRead + Unpin)) -> Result<Vec<u8>> {
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf).await?;
    let len = u32::from_le_bytes(len_buf) as usize;
    ensure!(
        (1..=MAX_HANDSHAKE_LEN * 2).contains(&len),
        "handshake reply length out of bounds"
    );
    let mut body = vec![0u8; len];
    reader.read_exact(&mut body).await?;
    Ok(body)
}
