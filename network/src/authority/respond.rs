//! 实时权威服务的异步请求解析、前置鉴权与按玩家限流入口（跨 QUIC/TCP 共享额度）。

use super::chat::{validate_chat_text, ChatKind, MAX_CHAT_BYTES, MAX_CHAT_POLL};
use super::command::{AuthorityCommand, MAX_CMD_LEN};
use super::service::AuthorityService;
use super::srv_cmd::{ServerCommand, MAX_SERVER_CMD_LEN};
use super::state::SimRequest;
use crate::dimension::DimScope;
use crate::RequestError;
use anyhow::{ensure, Context, Result};
use mw_session::{OpId, PlayerId, RateKind};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;

impl AuthorityService {
    pub(super) fn check_player_access(&self, ticket: &[u8; 32]) -> Result<PlayerId> {
        let (player, _) = self
            .grants
            .resolve_ticket(ticket)
            .context("access denied")?;
        self.grants.check_allowed(player)?;
        Ok(player)
    }

    fn check_rate(&self, player: PlayerId, kind: RateKind) -> Result<()> {
        // 房主走进程内会话，连挖和连发指令不按远端玩家限速。
        if self.grants.is_host(player) {
            return Ok(());
        }
        let now_ms = self.started.elapsed().as_millis() as u64;
        let mut rl = self.rate_limiter.lock().unwrap_or_else(|e| e.into_inner());
        if rl.check(player, kind, now_ms).is_err() {
            return Err(RequestError::Busy.into());
        }
        Ok(())
    }

    pub(crate) async fn respond(&self, reader: &mut (impl AsyncRead + Unpin)) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let op = OpId(reader.read_u64_le().await?);
        ensure!(op.0 > 0, "invalid operation id");
        let scope = DimScope::read(reader).await?;
        let len = reader.read_u32_le().await? as usize;
        ensure!((1..=MAX_CMD_LEN).contains(&len), "invalid command length");
        let mut raw = vec![0u8; len];
        reader.read_exact(&mut raw).await?;
        let cmd = AuthorityCommand::decode(&raw)?;
        let target = cmd.chunk_pos();
        let player = self.check_player_access(&ticket)?;
        self.dims
            .admit(player, &scope)
            .map_err(|rejection| anyhow::Error::from(rejection.status()))?;
        // 鉴权与限流在进入队列之前完成：无效或超限请求不占用模拟线程队列容量。
        self.grants
            .authorize_cmd(&ticket, &cmd)
            .context("command access denied")?;
        self.check_rate(player, RateKind::Command)?;
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::Command {
            ticket,
            op,
            scope,
            raw,
            cmd,
            target,
            reply,
        })?;
        let receipt = rx.await.context("authority stopped")??;
        Ok(receipt.encode().to_vec())
    }

    pub(crate) async fn respond_roster(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        self.check_player_access(&ticket)?;
        let (reply, rx) = oneshot::channel();
        self.queue
            .request(SimRequest::RosterQuery { ticket, reply })?;
        let snapshot = rx.await.context("authority stopped")??;
        snapshot.encode()
    }

    pub(crate) async fn respond_chat_send(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let msg_id = reader.read_u64_le().await?;
        ensure!(msg_id > 0, "invalid chat message id");
        let kind = ChatKind::from_byte(reader.read_u8().await?)?;
        kind.ensure_client_allowed()?;
        let len = reader.read_u32_le().await? as usize;
        ensure!((1..=MAX_CHAT_BYTES).contains(&len), "invalid chat length");
        let mut raw = vec![0u8; len];
        reader.read_exact(&mut raw).await?;
        let text = validate_chat_text(&raw)?;
        let player = self.check_player_access(&ticket)?;
        self.check_rate(player, RateKind::Chat)?;
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::ChatSend {
            ticket,
            msg_id,
            kind,
            text,
            reply,
        })?;
        let ack = rx.await.context("authority stopped")??;
        Ok(ack.encode().to_vec())
    }

    pub(crate) async fn respond_chat_poll(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let since_seq = reader.read_u64_le().await?;
        let max_count = (reader.read_u32_le().await? as usize).clamp(1, MAX_CHAT_POLL);
        self.check_player_access(&ticket)?;
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::ChatPoll {
            ticket,
            since_seq,
            max_count,
            reply,
        })?;
        let batch = rx.await.context("authority stopped")??;
        batch.encode()
    }

    pub(crate) async fn respond_server_cmd(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let op = OpId(reader.read_u64_le().await?);
        ensure!(op.0 > 0, "invalid operation id");
        let len = reader.read_u32_le().await? as usize;
        ensure!(
            (1..=MAX_SERVER_CMD_LEN).contains(&len),
            "invalid command length"
        );
        let mut raw = vec![0u8; len];
        reader.read_exact(&mut raw).await?;
        let raw_line = std::str::from_utf8(&raw)
            .context("server command must be valid utf8")?
            .to_owned();
        let player = self.check_player_access(&ticket)?;
        let cmd = ServerCommand::parse(&raw_line)?;
        let required = cmd.required_perm();
        ensure!(
            self.grants.has_command(player, required)
                // 房主在创造模式里也能用，要看服务端记的模式，留给模拟线程判。
                || (required.host_grantable() && self.grants.is_host(player)),
            "command permission denied: {}",
            required.as_str()
        );
        if let Some(target) = cmd.target_chunk() {
            self.grants
                .can_edit(&ticket, target)
                .context("chunk access denied")?;
        }
        self.check_rate(player, RateKind::Command)?;
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::ServerCommand {
            ticket,
            op,
            raw_line,
            cmd,
            reply,
        })?;
        let receipt = rx.await.context("authority stopped")??;
        receipt.encode()
    }
}
