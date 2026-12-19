//! 后台联机工作线程的异步操作实现：探测、重连回放、幂等命令提交、区块拉取与玩家列表轮询。

use super::{Worker, CHUNK_COOLDOWN, INITIAL_BACKOFF_MS, MAX_BACKOFF_MS, SYNC_INTERVAL};
use crate::SessionEvent;
use crate::SessionState;
use mw_network::authority::AuthorityCommand;
use mw_network::snapshot::Transfer;
use mw_session::OpId;
use mw_world::ChunkPos;
use std::time::{Duration, Instant};

impl Worker {
    pub(super) fn enter_reconnect(&mut self, err: String) {
        self.connected = false;
        self.outbox.pause();
        self.attempt = self.attempt.saturating_add(1);
        let backoff = self.backoff_ms;
        self.next_retry_at = Some(Instant::now() + Duration::from_millis(backoff));
        self.backoff_ms = (backoff.saturating_mul(2)).min(MAX_BACKOFF_MS);
        self.emit(SessionEvent::StateChanged(SessionState::Reconnecting {
            attempt: self.attempt,
            backoff_ms: backoff,
            last_error: err,
        }));
    }

    pub(super) async fn probe_alive(&self) -> Result<mw_network::Transport, String> {
        mw_network::probe(self.cfg.addr, self.cfg.mode, self.cfg.trust.clone())
            .await
            .map_err(|e| e.to_string())
    }

    pub(super) async fn try_connect(&mut self) {
        let started = Instant::now();
        match self.probe_alive().await {
            Ok(transport) => {
                let rtt_ms = started.elapsed().as_millis().min(u32::MAX as u128) as u32;
                self.connected = true;
                self.attempt = 0;
                self.backoff_ms = INITIAL_BACKOFF_MS;
                self.next_retry_at = None;
                self.cooldowns.clear();
                self.emit(SessionEvent::StateChanged(SessionState::Connected {
                    transport,
                    rtt_ms,
                }));
                self.replay_pending().await;
                let past = Instant::now() - Duration::from_secs(10);
                self.last_sync_at = past;
                self.last_roster_at = past;
            }
            Err(err) => self.enter_reconnect(err),
        }
    }

    async fn replay_pending(&mut self) {
        for (op, _digest, raw) in self.outbox.resume() {
            let Ok(cmd) = AuthorityCommand::decode(&raw) else {
                self.outbox.on_result(op);
                self.emit(SessionEvent::CommandErr {
                    op,
                    error: "invalid queued command".to_owned(),
                });
                continue;
            };
            if !self.send_op(op, cmd).await {
                break;
            }
        }
    }

    pub(super) async fn flush_queued_cmds(&mut self) {
        while self.connected {
            let Some(cmd) = self.queued_cmds.pop_front() else {
                break;
            };
            let encoded = match cmd.encode() {
                Ok(b) => b,
                Err(e) => {
                    self.emit(SessionEvent::CommandErr {
                        op: OpId(0),
                        error: e.to_string(),
                    });
                    continue;
                }
            };
            let (op, _) = match self.outbox.submit(encoded) {
                Ok(res) => res,
                Err(e) => {
                    self.queued_cmds.push_front(cmd);
                    self.enter_reconnect(format!("outbox error: {e:?}"));
                    break;
                }
            };
            if !self.send_op(op, cmd).await {
                break;
            }
        }
    }

    async fn send_op(&mut self, op: OpId, cmd: AuthorityCommand) -> bool {
        match self.client.submit_command(self.cfg.mode, op, &cmd).await {
            Ok((_transport, receipt)) => {
                self.outbox.on_result(op);
                let chunk = receipt.chunk;
                self.emit(SessionEvent::CommandAck { op, receipt });
                self.cooldowns.remove(&chunk);
                self.pending_chunks.push_back(chunk);
                self.fetch_chunk(chunk).await;
                true
            }
            Err(err) => {
                // 服务端忙或请求超时不是业务拒绝：命令留在发件箱，退避后按原操作号重发。
                let transient = mw_network::RequestError::of(&err)
                    .is_some_and(mw_network::RequestError::is_retryable);
                if transient {
                    self.enter_reconnect(err.to_string());
                    false
                } else if self.probe_alive().await.is_ok() {
                    self.outbox.on_result(op);
                    self.emit(SessionEvent::CommandErr {
                        op,
                        error: err.to_string(),
                    });
                    true
                } else {
                    self.enter_reconnect(err.to_string());
                    false
                }
            }
        }
    }

    pub(super) async fn fetch_chunk(&mut self, pos: ChunkPos) {
        if let Some(&until) = self.cooldowns.get(&pos) {
            if Instant::now() < until {
                return;
            }
            self.cooldowns.remove(&pos);
        }
        let op = self.next_scene_op();
        let had_base = self.views.contains_key(&pos);
        let base = self.views.get(&pos);
        match self
            .client
            .fetch_scene(self.cfg.mode, op, pos, base, self.blocks.as_ref(), None)
            .await
        {
            Ok((_transport, how, view)) => {
                if how != Transfer::Unchanged {
                    let scene = view.scene();
                    self.source.insert_cached(pos, &scene.chunk);
                    self.emit(SessionEvent::ChunkUpdated {
                        pos,
                        revision: scene.revision,
                        chunk: scene.chunk.clone(),
                    });
                }
                self.views.insert(pos, view);
            }
            Err(_) => {
                if had_base {
                    self.views.remove(&pos);
                } else {
                    self.cooldowns.insert(pos, Instant::now() + CHUNK_COOLDOWN);
                }
            }
        }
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
                if self.probe_alive().await.is_err() {
                    self.enter_reconnect(err.to_string());
                }
            }
        }
    }

    pub(super) async fn sync_chunks(&mut self) {
        while let Some(pos) = self.pending_chunks.pop_front() {
            if !self.connected {
                break;
            }
            self.fetch_chunk(pos).await;
        }
        if self.connected && self.last_sync_at.elapsed() >= SYNC_INTERVAL {
            self.last_sync_at = Instant::now();
            let list: Vec<ChunkPos> = self.loaded.iter().copied().collect();
            for pos in list {
                if !self.connected {
                    break;
                }
                self.fetch_chunk(pos).await;
            }
        }
    }
}
