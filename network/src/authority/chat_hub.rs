//! 实时权威服务端聊天广播与去重缓冲（运行在独占模拟线程上）。

use super::chat::{ChatBatch, ChatKind, ChatMessage, ChatSendAck, MAX_CHAT_HISTORY, MAX_CHAT_POLL};
use anyhow::{ensure, Context, Result};
use mw_session::{digest, Digest, PlayerId};
use std::collections::{BTreeMap, VecDeque};

/// 服务端去重表最大条目数。
const MAX_CHAT_DEDUP: usize = 4096;

/// 运行在权威模拟线程内的有界聊天广播与去重缓冲。
pub(super) struct ChatHub {
    next_seq: u64,
    history: VecDeque<ChatMessage>,
    dedup: BTreeMap<(PlayerId, u64), (u64, Digest)>,
    dedup_order: VecDeque<(PlayerId, u64)>,
}

impl Default for ChatHub {
    fn default() -> Self {
        Self {
            next_seq: 1,
            history: VecDeque::new(),
            dedup: BTreeMap::new(),
            dedup_order: VecDeque::new(),
        }
    }
}

impl ChatHub {
    /// 受理并去重一条玩家聊天消息；同 `(sender, msg_id)` 同载荷幂等返回原序号，异载荷拒绝。
    pub(super) fn send(
        &mut self,
        sender: PlayerId,
        msg_id: u64,
        kind: ChatKind,
        text: String,
    ) -> Result<ChatSendAck> {
        ensure!(msg_id > 0, "invalid chat message id");
        kind.ensure_client_allowed()?;
        let mut d_in = Vec::with_capacity(1 + text.len());
        d_in.push(kind as u8);
        d_in.extend_from_slice(text.as_bytes());
        let d = digest(&d_in);
        let key = (sender, msg_id);
        if let Some(&(seq, old_d)) = self.dedup.get(&key) {
            ensure!(old_d == d, "chat message id conflict");
            return Ok(ChatSendAck {
                seq,
                sender,
                msg_id,
                duplicate: true,
            });
        }
        let seq = self.push_message(sender, msg_id, kind, text)?;
        if self.dedup.len() >= MAX_CHAT_DEDUP {
            if let Some(evicted) = self.dedup_order.pop_front() {
                self.dedup.remove(&evicted);
            }
        }
        self.dedup.insert(key, (seq, d));
        self.dedup_order.push_back(key);
        Ok(ChatSendAck {
            seq,
            sender,
            msg_id,
            duplicate: false,
        })
    }

    /// 写入一条服务端系统通知（例如踢出/封禁公告）。
    pub(super) fn system_notice(&mut self, text: String) -> Result<u64> {
        self.push_message(PlayerId(0), 0, ChatKind::System, text)
    }

    fn push_message(
        &mut self,
        sender: PlayerId,
        msg_id: u64,
        kind: ChatKind,
        text: String,
    ) -> Result<u64> {
        let seq = self.next_seq;
        self.next_seq = self
            .next_seq
            .checked_add(1)
            .context("chat sequence overflow")?;
        if self.history.len() >= MAX_CHAT_HISTORY {
            self.history.pop_front();
        }
        self.history.push_back(ChatMessage {
            seq,
            sender,
            msg_id,
            kind,
            text,
        });
        Ok(seq)
    }

    /// 按 `since_seq` 增量拉取广播消息，最多返回 `max_count.min(MAX_CHAT_POLL)` 条。
    pub(super) fn poll_since(&self, since_seq: u64, max_count: usize) -> ChatBatch {
        let cap = max_count.clamp(1, MAX_CHAT_POLL);
        let latest_seq = self.next_seq.saturating_sub(1);
        let truncated = self
            .history
            .front()
            .is_some_and(|first| first.seq > since_seq.saturating_add(1));
        let messages = self
            .history
            .iter()
            .filter(|m| m.seq > since_seq)
            .take(cap)
            .cloned()
            .collect();
        ChatBatch {
            latest_seq,
            truncated,
            messages,
        }
    }
}
