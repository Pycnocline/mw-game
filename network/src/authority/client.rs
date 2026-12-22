//! 无图形实时联机客户端库：封装安全握手、场景同步与幂等命令提交。

use super::command::{AuthorityCommand, CommandReceipt, CMD_REQUEST};
use super::handshake::{encode_request, HandshakeReply, MAX_HANDSHAKE_LEN};
use super::inv_query::{InvSnapshot, INV_REQUEST};
use super::roster::{RosterSnapshot, MAX_ROSTER_PLAYERS, ROSTER_REQUEST};
use super::srv_cmd::{ServerCommandReceipt, MAX_SERVER_CMD_LEN, SERVER_CMD_REQUEST};
use crate::dimension::DimScope;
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
use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
};
use tokio::io::AsyncReadExt;
use tokio::time::timeout;

/// 无图形的实时权威服务端连接客户端。票据仅在内存中持有，不打印或落盘。
pub struct LiveClient {
    pub(super) session: Arc<Session>,
    pub(super) ticket: [u8; 32],
    outbox: Outbox,
    scope: Mutex<DimScope>,
    pub(super) tables: crate::sync::KnownTables,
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
            scope: Mutex::new(DimScope::main()),
            tables: Default::default(),
        }
    }

    /// 客户端当前认定的维度作用域。新连接在主维度、代次 0；
    /// [`Self::fetch_spawn`] 与 [`Self::set_scope`] 会更新它。
    pub fn scope(&self) -> DimScope {
        self.scope.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// 采用权威端告知的新作用域（换维度、重连之后）。
    /// 此后以旧作用域发出、尚未返回的请求，其回复会被丢弃并报 [`RequestError::StaleDimension`]。
    pub fn set_scope(&self, scope: DimScope) {
        *self.scope.lock().unwrap_or_else(|e| e.into_inner()) = scope;
    }

    /// 回复到达时核对：发出请求时的作用域必须仍是当前作用域，否则丢弃迟到的回复并报
    /// [`RequestError::StaleDimension`]。
    pub fn ensure_current(&self, sent: &DimScope) -> Result<()> {
        ensure!(&self.scope() == sent, RequestError::StaleDimension);
        Ok(())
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
        let scope = self.scope();
        let client =
            SceneClient::with_session(self.session.clone(), self.ticket).with_scope(scope.clone());
        let fetched = match local_items {
            Some(items) => {
                client
                    .fetch_with_items(mode, op, pos, base, blocks, items)
                    .await
            }
            None => client.fetch(mode, op, pos, base, blocks).await,
        }?;
        // 迟到的旧维度区块不得进入新维度的视图。
        self.ensure_current(&scope)?;
        Ok(fetched)
    }

    /// 对目标区块表达加载需求。等待主机安装后再用场景操作号读取内容。
    pub async fn prepare_chunk(&self, mode: Mode, pos: ChunkPos) -> Result<()> {
        let scope = self.scope();
        let mut req = super::INTEREST_REQUEST.to_vec();
        req.extend(self.ticket);
        scope.encode_into(&mut req);
        for c in [pos.x, pos.y, pos.z] {
            req.extend(c.to_le_bytes());
        }
        let (_, mut reply) = self.session.request(mode, &req).await?;
        ensure!(
            timeout(REQUEST_DEADLINE, reply.read_u8()).await?? == 1,
            "invalid terrain reply"
        );
        self.ensure_current(&scope)
    }

    /// 使用显式 `OpId` 提交一条权威命令；相同 `OpId` 与载荷可跨 QUIC/TCP 安全重试。
    pub async fn submit_command(
        &self,
        mode: Mode,
        op: OpId,
        cmd: &AuthorityCommand,
    ) -> Result<(Transport, CommandReceipt)> {
        ensure!(op.0 > 0, "invalid operation id");
        let scope = self.scope();
        self.submit_command_in(mode, op, &scope, cmd).await
    }

    /// 以显式作用域提交命令。重试同一操作号时必须沿用最初的作用域：作用域是回执摘要的一部分。
    pub async fn submit_command_in(
        &self,
        mode: Mode,
        op: OpId,
        scope: &DimScope,
        cmd: &AuthorityCommand,
    ) -> Result<(Transport, CommandReceipt)> {
        ensure!(op.0 > 0, "invalid operation id");
        let body = cmd.encode()?;
        let mut req = Vec::with_capacity(CMD_REQUEST.len() + 32 + 8 + 4 + body.len() + 32);
        req.extend_from_slice(CMD_REQUEST);
        req.extend_from_slice(&self.ticket);
        req.extend_from_slice(&op.0.to_le_bytes());
        scope.encode_into(&mut req);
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
        ensure!(cmd.receipt_target_ok(receipt.chunk), "wrong command target");
        // 回执属于发出时的维度；玩家已切走时丢弃，结果用 `query_command_in` 以原作用域核对。
        self.ensure_current(scope)?;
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

    /// 取回自己当前模式的服务端权威背包（字节与修订）。解码由持有物品表的调用方完成。
    pub async fn fetch_inventory(&self, mode: Mode) -> Result<(Transport, InvSnapshot)> {
        let mut req = Vec::with_capacity(INV_REQUEST.len() + 32);
        req.extend_from_slice(INV_REQUEST);
        req.extend_from_slice(&self.ticket);
        let (transport, mut reply) = self.session.request(mode, &req).await?;
        let snapshot = timeout(REQUEST_DEADLINE, InvSnapshot::read_from(&mut reply))
            .await
            .context("inventory request timed out")??;
        Ok((transport, snapshot))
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
            if matches!(
                RequestError::of(err),
                Some(RequestError::ResyncRequired | RequestError::StaleDimension)
            ) {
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
