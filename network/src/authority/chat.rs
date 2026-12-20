//! 实时权威服务端聊天广播通道（`MWH1` 发送 / `MWH2` 拉取）。
//!
//! 每条聊天消息分配单调递增序号，按 `(PlayerId, msg_id)` 幂等去重并检测载荷冲突，
//! 内存队列与去重表均为有界容器。

use anyhow::{bail, ensure, Context, Result};
use mw_session::PlayerId;

pub(crate) const CHAT_SEND_REQUEST: &[u8; 4] = b"MWH1";
pub(crate) const CHAT_POLL_REQUEST: &[u8; 4] = b"MWH2";

/// 单条聊天正文允许的最大 UTF-8 字节长度。
pub const MAX_CHAT_BYTES: usize = 512;
/// 服务端内存中保留的最大广播聊天消息条数。
pub const MAX_CHAT_HISTORY: usize = 256;
/// 单次拉取最多返回的聊天消息条数。
pub const MAX_CHAT_POLL: usize = 64;

/// 聊天消息类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ChatKind {
    /// 普通玩家发言。
    Say = 0,
    /// 动作描述（`/me`）。
    Action = 1,
    /// 服务端系统公告。
    System = 2,
}

impl ChatKind {
    /// 从线上字节解析聊天消息类别。
    pub fn from_byte(b: u8) -> Result<Self> {
        match b {
            0 => Ok(Self::Say),
            1 => Ok(Self::Action),
            2 => Ok(Self::System),
            other => bail!("unknown chat kind {other}"),
        }
    }

    /// 校验客户端上传允许的类别（禁止伪造系统消息）。
    pub fn ensure_client_allowed(self) -> Result<()> {
        ensure!(
            matches!(self, Self::Say | Self::Action),
            "client cannot send system chat"
        );
        Ok(())
    }
}

/// 校验聊天正文：须为非空、无控制字符且不超过 [`MAX_CHAT_BYTES`] 的有效 UTF-8。
pub fn validate_chat_text(raw: &[u8]) -> Result<String> {
    ensure!(
        !raw.is_empty() && raw.len() <= MAX_CHAT_BYTES,
        "chat length out of range"
    );
    let text = std::str::from_utf8(raw).context("chat text must be valid utf8")?;
    ensure!(
        !text.bytes().any(|b| b < 0x20 || b == 0x7f),
        "chat text contains control characters"
    );
    let trimmed = text.trim();
    ensure!(!trimmed.is_empty(), "chat text is empty");
    Ok(trimmed.to_owned())
}

/// 广播队列中的一条权威聊天消息。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatMessage {
    /// 服务端单调递增的消息序号（从 `1` 开始）。
    pub seq: u64,
    /// 已验票据对应的发送者玩家编号（系统消息为 `PlayerId(0)`）。
    pub sender: PlayerId,
    /// 发送方提交的消息去重编号。
    pub msg_id: u64,
    /// 消息类别。
    pub kind: ChatKind,
    /// 经校验的 UTF-8 正文。
    pub text: String,
}

impl ChatMessage {
    /// 编码为规范小端字节序列。
    pub fn encode(&self) -> Result<Vec<u8>> {
        let bytes = self.text.as_bytes();
        ensure!(bytes.len() <= MAX_CHAT_BYTES, "chat text too large");
        let mut out = Vec::with_capacity(29 + bytes.len());
        out.extend_from_slice(&self.seq.to_le_bytes());
        out.extend_from_slice(&self.sender.0.to_le_bytes());
        out.extend_from_slice(&self.msg_id.to_le_bytes());
        out.push(self.kind as u8);
        out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(bytes);
        Ok(out)
    }

    /// 从规范小端字节序列前缀解码一条聊天消息，返回消息与剩余字节切片。
    pub fn decode_prefix(bytes: &[u8]) -> Result<(Self, &[u8])> {
        ensure!(bytes.len() >= 29, "truncated chat message");
        let seq = u64::from_le_bytes(bytes[0..8].try_into()?);
        let sender = PlayerId(u64::from_le_bytes(bytes[8..16].try_into()?));
        let msg_id = u64::from_le_bytes(bytes[16..24].try_into()?);
        let kind = ChatKind::from_byte(bytes[24])?;
        let len = u32::from_le_bytes(bytes[25..29].try_into()?) as usize;
        ensure!(len <= MAX_CHAT_BYTES, "chat message too large");
        let end = 29usize.checked_add(len).context("chat length overflow")?;
        ensure!(bytes.len() >= end, "truncated chat text");
        let text = std::str::from_utf8(&bytes[29..end])
            .context("invalid chat utf8")?
            .to_owned();
        Ok((
            Self {
                seq,
                sender,
                msg_id,
                kind,
                text,
            },
            &bytes[end..],
        ))
    }
}

/// 服务端受理聊天发送后返回的幂等确认回执。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChatSendAck {
    /// 服务端分配的广播序号。
    pub seq: u64,
    /// 已验发送者玩家编号。
    pub sender: PlayerId,
    /// 原始消息去重编号。
    pub msg_id: u64,
    /// 是否命中去重表（未重复广播）。
    pub duplicate: bool,
}

impl ChatSendAck {
    /// 编码为 25 字节规范小端序列。
    pub fn encode(self) -> [u8; 25] {
        let mut out = [0u8; 25];
        out[0..8].copy_from_slice(&self.seq.to_le_bytes());
        out[8..16].copy_from_slice(&self.sender.0.to_le_bytes());
        out[16..24].copy_from_slice(&self.msg_id.to_le_bytes());
        out[24] = u8::from(self.duplicate);
        out
    }

    /// 从 25 字节小端序列解码确认回执。
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let raw: &[u8; 25] = bytes.try_into().context("invalid chat ack length")?;
        let duplicate = match raw[24] {
            0 => false,
            1 => true,
            other => bail!("invalid chat duplicate flag {other}"),
        };
        Ok(Self {
            seq: u64::from_le_bytes(raw[0..8].try_into()?),
            sender: PlayerId(u64::from_le_bytes(raw[8..16].try_into()?)),
            msg_id: u64::from_le_bytes(raw[16..24].try_into()?),
            duplicate,
        })
    }
}

/// 服务端按序号增量拉取返回的聊天批次。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatBatch {
    /// 服务端当前最新广播序号。
    pub latest_seq: u64,
    /// 因队列容量淘汰而跳过旧消息时为 `true`。
    pub truncated: bool,
    /// 序号严格大于请求游标且按升序排列的消息列表。
    pub messages: Vec<ChatMessage>,
}

impl ChatBatch {
    /// 编码为规范小端字节序列。
    pub fn encode(&self) -> Result<Vec<u8>> {
        ensure!(self.messages.len() <= MAX_CHAT_POLL, "chat batch too large");
        let mut out = Vec::with_capacity(13 + self.messages.len() * 64);
        out.extend_from_slice(&self.latest_seq.to_le_bytes());
        out.push(u8::from(self.truncated));
        out.extend_from_slice(&(self.messages.len() as u32).to_le_bytes());
        for msg in &self.messages {
            out.extend_from_slice(&msg.encode()?);
        }
        Ok(out)
    }

    /// 从规范小端字节序列解码聊天批次并拒绝尾部多余字节。
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() >= 13, "truncated chat batch header");
        let latest_seq = u64::from_le_bytes(bytes[0..8].try_into()?);
        let truncated = match bytes[8] {
            0 => false,
            1 => true,
            other => bail!("invalid chat truncated flag {other}"),
        };
        let count = u32::from_le_bytes(bytes[9..13].try_into()?) as usize;
        ensure!(count <= MAX_CHAT_POLL, "chat batch count too large");
        let mut rest = &bytes[13..];
        let mut messages = Vec::with_capacity(count);
        for _ in 0..count {
            let (msg, next) = ChatMessage::decode_prefix(rest)?;
            messages.push(msg);
            rest = next;
        }
        ensure!(rest.is_empty(), "trailing bytes in chat batch");
        Ok(Self {
            latest_seq,
            truncated,
            messages,
        })
    }
}
