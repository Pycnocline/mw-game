//! 后台联机工作线程的聊天广播收发与服务端斜杠命令提交。

use super::{Worker, CHAT_POLL_INTERVAL};
use crate::SessionEvent;
use mw_network::authority::{
    ChatBatch, ChatKind, ServerCommand, ServerCommandOutcome, MAX_CHAT_POLL,
};
use mw_network::RequestError;
use mw_session::OpId;
use std::time::Instant;

impl Worker {
    pub(super) async fn flush_chat(&mut self) {
        while self.connected {
            let Some((msg_id, kind, text)) = self.pending_chat.front().cloned() else {
                break;
            };
            match self
                .client
                .send_chat(self.cfg.mode, msg_id, kind, &text)
                .await
            {
                Ok(_) => {
                    self.pending_chat.pop_front();
                    self.poll_chat().await;
                }
                Err(err) => {
                    let transient = RequestError::of(&err).is_some_and(RequestError::is_retryable);
                    if transient {
                        self.enter_reconnect(err.to_string());
                        break;
                    } else if self.probe_alive().await.is_ok() {
                        self.pending_chat.pop_front();
                        self.emit(SessionEvent::ChatErr {
                            error: err.to_string(),
                        });
                    } else {
                        self.enter_reconnect(err.to_string());
                        break;
                    }
                }
            }
        }
    }

    pub(super) async fn poll_chat(&mut self) {
        self.last_chat_at = Instant::now();
        match self
            .client
            .fetch_chat(self.cfg.mode, self.chat_cursor, MAX_CHAT_POLL as u32)
            .await
        {
            Ok((_transport, batch)) => self.apply_chat_batch(batch),
            Err(err) => {
                if self.probe_alive().await.is_err() {
                    self.enter_reconnect(err.to_string());
                }
            }
        }
    }

    pub(super) fn apply_chat_batch(&mut self, batch: ChatBatch) {
        // latest_seq 是广播尾部，可能超出本页。只确认实际收到的消息。
        if batch.truncated {
            self.emit(SessionEvent::ChatErr {
                error: "earlier messages have expired".to_owned(),
            });
        }
        for msg in batch.messages {
            if msg.seq <= self.chat_cursor {
                continue;
            }
            self.chat_cursor = msg.seq;
            self.emit(SessionEvent::ChatMessage {
                seq: msg.seq,
                sender: msg.sender,
                kind: msg.kind,
                text: msg.text,
            });
        }
    }

    pub(super) fn chat_poll_due(&self) -> bool {
        self.connected && self.last_chat_at.elapsed() >= CHAT_POLL_INTERVAL
    }

    pub(super) async fn flush_srv_cmds(&mut self) {
        while self.connected {
            let Some(line) = self.queued_srv_cmds.pop_front() else {
                break;
            };
            let (op, _) = match self.srv_outbox.submit(line.as_bytes().to_vec()) {
                Ok(pair) => pair,
                Err(e) => {
                    self.queued_srv_cmds.push_front(line);
                    self.enter_reconnect(format!("server command outbox error: {e:?}"));
                    break;
                }
            };
            if !self.send_srv_op(op, line).await {
                break;
            }
        }
    }

    // 跨世界实例时原操作的结果不明，旧命令和聊天均不能发送到新实例。
    pub(super) fn expire_server_requests(&mut self) {
        for (op, _, _) in self.srv_outbox.resume() {
            self.srv_outbox.on_result(op);
            self.emit(SessionEvent::ServerCommandResult {
                op,
                ok: false,
                revision: 0,
                message: "server restarted, command outcome unknown".to_owned(),
            });
        }
        if !self.pending_chat.is_empty() || !self.queued_srv_cmds.is_empty() {
            self.emit(SessionEvent::ChatErr {
                error: "server restarted, queued messages and commands canceled".to_owned(),
            });
        }
        self.pending_chat.clear();
        self.queued_srv_cmds.clear();
        self.chat_cursor = 0;
    }

    pub(super) async fn replay_pending_srv_cmds(&mut self) {
        for (op, _digest, raw) in self.srv_outbox.resume() {
            let Ok(line) = String::from_utf8(raw) else {
                self.srv_outbox.on_result(op);
                self.emit(SessionEvent::ServerCommandResult {
                    op,
                    ok: false,
                    revision: 0,
                    message: "invalid queued server command".to_owned(),
                });
                continue;
            };
            if !self.send_srv_op(op, line).await {
                break;
            }
        }
    }

    async fn send_srv_op(&mut self, op: OpId, line: String) -> bool {
        match self
            .client
            .submit_server_command(self.cfg.mode, op, &line)
            .await
        {
            Ok((_transport, receipt)) => {
                self.srv_outbox.on_result(op);
                if receipt.outcome == ServerCommandOutcome::Applied {
                    if let Ok(ServerCommand::Tp { pos }) = ServerCommand::parse(&line) {
                        self.install_spawn(pos.map(|v| v as f32));
                    }
                }
                self.emit(SessionEvent::ServerCommandResult {
                    op,
                    ok: true,
                    revision: receipt.revision,
                    message: receipt.message,
                });
                if let Some(chunk) = receipt.chunk {
                    self.cooldowns.remove(&chunk);
                    self.fetch_chunk(chunk, true).await;
                }
                true
            }
            Err(err) if RequestError::of(&err) == Some(RequestError::ResyncRequired) => {
                self.srv_outbox.on_result(op);
                self.emit(SessionEvent::ServerCommandResult {
                    op,
                    ok: false,
                    revision: 0,
                    message: err.to_string(),
                });
                true
            }
            Err(err) => {
                let transient = RequestError::of(&err).is_some_and(RequestError::is_retryable);
                if transient {
                    self.enter_reconnect(err.to_string());
                    false
                } else if self.probe_alive().await.is_ok() {
                    self.srv_outbox.on_result(op);
                    self.emit(SessionEvent::ServerCommandResult {
                        op,
                        ok: false,
                        revision: 0,
                        message: err.to_string(),
                    });
                    true
                } else {
                    self.enter_reconnect(err.to_string());
                    false
                }
            }
        }
    }

    pub(super) fn enqueue_chat(&mut self, kind: ChatKind, text: String) {
        let id = self.next_chat_id;
        self.next_chat_id = self.next_chat_id.saturating_add(1).max(1);
        self.pending_chat.push_back((id, kind, text));
    }

    pub(super) async fn poll_roster(&mut self) {
        self.last_roster_at = Instant::now();
        match self.client.fetch_roster(self.cfg.mode).await {
            Ok((_transport, snap)) => {
                let players = snap
                    .players
                    .into_iter()
                    .map(|id| crate::PlayerInfo { id })
                    .collect();
                self.emit(SessionEvent::Roster {
                    revision: snap.revision,
                    players,
                });
            }
            Err(err) => {
                if !self.stop_on_protocol_error(RequestError::of(&err)) {
                    self.enter_reconnect(err.to_string());
                }
            }
        }
    }
}
