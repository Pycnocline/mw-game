//! 后台联机工作线程的异步操作实现：探测、重连回放、幂等命令提交、区块拉取与玩家列表轮询。

use super::{Worker, CHUNK_COOLDOWN, INITIAL_BACKOFF_MS, MAX_BACKOFF_MS, SYNC_INTERVAL};
use crate::SessionEvent;
use crate::SessionState;
use mw_network::authority::AuthorityCommand;
use mw_network::snapshot::Transfer;
use mw_network::RequestError;
use mw_session::OpId;
use mw_world::{BlockPos, ChunkPos};
use std::time::{Duration, Instant};

impl Worker {
    pub(super) fn enter_reconnect(&mut self, err: String) {
        self.reset_actors();
        self.connected = false;
        self.outbox.pause();
        self.srv_outbox.pause();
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

    fn reject_handshake(
        &mut self,
        mismatch: mw_network::authority::RequirementMismatch,
        server: mw_network::authority::PackRequirements,
    ) {
        let reason = mismatch.to_string();
        self.connected = false;
        self.next_retry_at = None;
        self.outbox.pause();
        self.queued_cmds.clear();
        self.emit(SessionEvent::HandshakeRejected { mismatch, server });
        self.emit(SessionEvent::StateChanged(SessionState::Disconnected {
            reason,
        }));
    }

    pub(super) async fn try_connect(&mut self) {
        let started = Instant::now();
        if let Err(err) = self.probe_alive().await {
            self.enter_reconnect(err);
            return;
        }
        let reply = self
            .client
            .handshake_packs(
                self.cfg.mode,
                &self.cfg.expected_packs,
                self.cfg.appearance_pack.as_deref(),
            )
            .await;
        match reply {
            Ok((transport, mw_network::authority::HandshakeReply::Accepted { server })) => {
                if let Err(mismatch) = server.verify_client(&self.cfg.expected_packs) {
                    self.reject_handshake(mismatch, server);
                    return;
                }
                let rtt_ms = started.elapsed().as_millis().min(u32::MAX as u128) as u32;
                self.connected = true;
                self.attempt = 0;
                self.backoff_ms = INITIAL_BACKOFF_MS;
                self.next_retry_at = None;
                self.cooldowns.clear();
                self.emit(SessionEvent::HandshakeAccepted {
                    transport,
                    requirements: server,
                });
                self.emit(SessionEvent::StateChanged(SessionState::Connected {
                    transport,
                    rtt_ms,
                }));
                self.replay_pending().await;
                if self.connected {
                    self.replay_pending_srv_cmds().await;
                }
                let past = Instant::now() - Duration::from_secs(10);
                self.last_sync_at = past;
                self.last_chat_at = past;
                self.last_roster_at = past;
            }
            Ok((_, mw_network::authority::HandshakeReply::Rejected { mismatch, server })) => {
                self.reject_handshake(mismatch, server);
            }
            Err(err) => self.enter_reconnect(err.to_string()),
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
            Err(err) if RequestError::of(&err) == Some(RequestError::ResyncRequired) => {
                // 回执过期无法证明命令是否执行。先停止重放，再核对目标区块。
                self.outbox.on_result(op);
                self.check_expired_command(op, cmd).await;
                true
            }
            Err(err) => {
                // 服务端忙或请求超时不是业务拒绝：命令留在发件箱，退避后按原操作号重发。
                let transient = RequestError::of(&err).is_some_and(RequestError::is_retryable);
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

    async fn check_expired_command(&mut self, op: OpId, cmd: AuthorityCommand) {
        let AuthorityCommand::PlaceBlock {
            pos: [x, y, z],
            block,
        } = cmd;
        let pos = BlockPos::new(x, y, z);
        let chunk = pos.chunk();
        self.cooldowns.remove(&chunk);
        self.views.remove(&chunk);
        self.fetch_chunk(chunk).await;
        // 即使方块状态吻合，也可能由其他玩家改动，不能据此生成 CommandAck。
        let state = match (self.views.get(&chunk), self.blocks.lookup(&block)) {
            (Some(view), Some(id)) if view.scene().chunk.get(pos.local()) == id => {
                "target currently matches"
            }
            (Some(_), Some(_)) => "target currently differs",
            _ => "target state unavailable",
        };
        self.emit(SessionEvent::CommandErr {
            op,
            error: format!("receipt expired, command outcome unknown, {state}"),
        });
    }

    pub(super) async fn fetch_chunk(&mut self, pos: ChunkPos) {
        if let Some(&until) = self.cooldowns.get(&pos) {
            if Instant::now() < until {
                return;
            }
            self.cooldowns.remove(&pos);
        }
        let op = self.next_scene_op();
        let base = self.views.get(&pos);
        let mut result = self
            .client
            .fetch_scene(self.cfg.mode, op, pos, base, self.blocks.as_ref(), None)
            .await;
        if result
            .as_ref()
            .is_err_and(|err| RequestError::of(err) == Some(RequestError::ResyncRequired))
        {
            // 只读请求允许换号取全量。最多立即重试一次，避免连续过期时阻塞命令。
            self.views.remove(&pos);
            if op.0 != u64::MAX {
                let fresh = self.next_scene_op();
                result = self
                    .client
                    .fetch_scene(self.cfg.mode, fresh, pos, None, self.blocks.as_ref(), None)
                    .await;
            }
        }
        match result {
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
                if self.views.remove(&pos).is_none() {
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
        if let Some(actors) = &mut self.actors {
            actors.tick(&self.client, &self.cfg).await;
        }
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
