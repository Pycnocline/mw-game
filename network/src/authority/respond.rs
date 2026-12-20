//! 实时权威服务的异步请求解析与前置鉴权入口（运行在网络线程，通过有界队列转发给模拟线程）。

use super::chat::{validate_chat_text, ChatKind, MAX_CHAT_BYTES, MAX_CHAT_POLL};
use super::command::{AuthorityCommand, MAX_CMD_LEN};
use super::service::AuthorityService;
use super::srv_cmd::{ServerCommand, MAX_SERVER_CMD_LEN};
use super::state::SimRequest;
use anyhow::{ensure, Context, Result};
use mw_session::OpId;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;

impl AuthorityService {
    pub(crate) async fn respond(&self, reader: &mut (impl AsyncRead + Unpin)) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let op = OpId(reader.read_u64_le().await?);
        ensure!(op.0 > 0, "invalid operation id");
        let len = reader.read_u32_le().await? as usize;
        ensure!((1..=MAX_CMD_LEN).contains(&len), "invalid command length");
        let mut raw = vec![0u8; len];
        reader.read_exact(&mut raw).await?;
        let cmd = AuthorityCommand::decode(&raw)?;
        let target = cmd.chunk_pos();
        // 鉴权在进入队列之前完成：无效票据不占用模拟线程的队列容量。
        self.grants
            .authorize(&ticket, target)
            .context("command access denied")?;
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::Command {
            ticket,
            op,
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
        self.grants
            .authorize_any(&ticket)
            .context("roster access denied")?;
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
        self.grants
            .authorize_any(&ticket)
            .context("chat access denied")?;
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
        self.grants
            .authorize_any(&ticket)
            .context("chat access denied")?;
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
        let (player, _) = self
            .grants
            .authorize_any(&ticket)
            .context("command access denied")?;
        let cmd = ServerCommand::parse(&raw_line)?;
        let required = cmd.required_perm();
        ensure!(
            self.grants.has_command(player, required),
            "command permission denied: {}",
            required.as_str()
        );
        if let Some(target) = cmd.target_chunk() {
            self.grants
                .authorize(&ticket, target)
                .context("chunk access denied")?;
        }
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
