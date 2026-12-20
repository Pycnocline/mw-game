//! 客户端的聊天收发（与命令提交分文件，保持单文件体量）。

use super::chat::{
    ChatBatch, ChatKind, ChatSendAck, CHAT_POLL_REQUEST, CHAT_SEND_REQUEST, MAX_CHAT_BYTES,
    MAX_CHAT_POLL,
};
use super::LiveClient;
use crate::{limits::REQUEST_DEADLINE, Mode, Transport};
use anyhow::{ensure, Context, Result};
use tokio::io::AsyncReadExt;
use tokio::time::timeout;

impl LiveClient {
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
}
