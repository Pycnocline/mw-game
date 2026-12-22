//! 后台联机工作线程的异步操作实现：探测、重连回放、幂等命令提交、区块拉取与玩家列表轮询。

use super::chunks::feet_chunk;
use super::{Worker, INITIAL_BACKOFF_MS, MAX_BACKOFF_MS, SYNC_INTERVAL};
use crate::SessionEvent;
use crate::SessionState;
use mw_network::snapshot::Transfer;
use mw_network::RequestError;
use mw_world::{BlockPos, ChunkPos};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

impl Worker {
    pub(super) fn enter_reconnect(&mut self, err: String) {
        self.reset_actors();
        self.connected = false;
        self.reset_scenes();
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

    pub(super) async fn probe_alive(&mut self) -> Result<mw_network::Transport, String> {
        mw_network::probe(self.cfg.addr, self.cfg.mode, self.cfg.trust.clone())
            .await
            .map_err(|e| {
                self.stop_on_protocol_error(RequestError::of(&e));
                e.to_string()
            })
    }

    pub(super) fn install_spawn(&mut self, feet: [f32; 3]) {
        self.cooldowns.clear();
        self.reset_scenes();
        self.collision.clear();
        let center = feet.iter().all(|f| f.is_finite()).then(|| feet_chunk(feet));
        self.server_chunk_center = center;
        let [x, y, z] = feet;
        for xx in [x - 0.3, x + 0.3] {
            for yy in [y - 1., y + 1.8] {
                for zz in [z - 0.3, z + 0.3] {
                    let [i, j, k] = [xx, yy, zz].map(|v| v.floor() as i32);
                    self.collision.insert(BlockPos::new(i, j, k).chunk());
                }
            }
        }
        self.presence.spawn_serial = self.presence.spawn_serial.wrapping_add(1);
        if let Some(fetcher) = &self.fetcher {
            let [x, y, z] = feet.map(|v| v.floor() as i32);
            let _ = fetcher.ask.send(super::fetcher::Ask::Spawn {
                at: BlockPos::new(x, y, z).chunk(),
                view: self.view,
                serial: self.presence.spawn_serial,
            });
        }
        self.emit(SessionEvent::Spawn { feet });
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
        self.srv_outbox.pause();
        for (prediction, _) in std::mem::take(&mut self.queued_cmds) {
            self.emit(SessionEvent::CommandErr {
                prediction,
                op: None,
                failure: crate::CommandFailure::NotSent,
                error: reason.clone(),
            });
        }
        self.emit(SessionEvent::HandshakeRejected { mismatch, server });
        self.emit(SessionEvent::StateChanged(SessionState::Disconnected {
            reason,
        }));
    }

    pub(super) async fn try_connect(&mut self) {
        let started = Instant::now();
        if let Err(err) = self.probe_alive().await {
            if self.next_retry_at.is_some() {
                self.enter_reconnect(err);
            }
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
                self.emit(SessionEvent::HandshakeAccepted {
                    transport,
                    requirements: server,
                });
                let spawn = match self.client.fetch_spawn(self.cfg.mode).await {
                    Ok(spawn) => spawn,
                    Err(error) => {
                        if !self.stop_on_protocol_error(RequestError::of(&error)) {
                            self.enter_reconnect(error.to_string());
                        }
                        return;
                    }
                };
                let previous = self.instance.replace(spawn.instance);
                let same_instance = previous == Some(spawn.instance);
                if previous.is_some() && !same_instance {
                    self.expire_server_requests();
                    self.min_server_serial = self.presence.spawn_serial.wrapping_add(1);
                }
                self.leave_presence().await;
                self.outbox.advance_past(spawn.commands);
                self.srv_outbox.advance_past(spawn.server_commands);
                self.scene_op.fetch_max(spawn.scenes.0, Ordering::Relaxed);
                self.view = spawn.view;
                self.install_spawn(spawn.feet);
                self.connected = true;
                self.attempt = 0;
                self.backoff_ms = INITIAL_BACKOFF_MS;
                self.next_retry_at = None;
                self.cooldowns.clear();
                self.emit(SessionEvent::StateChanged(SessionState::Connected {
                    transport,
                    rtt_ms,
                }));
                self.recover_pending(same_instance).await;
                if self.connected {
                    self.replay_pending_srv_cmds().await;
                }
                let past = Instant::now() - Duration::from_secs(10);
                self.last_sync_at = past;
                self.last_chat_at = past;
                self.last_roster_at = past;
                self.last_inv_at = past;
                self.inv_rev = None;
            }
            Ok((_, mw_network::authority::HandshakeReply::Rejected { mismatch, server })) => {
                self.reject_handshake(mismatch, server);
            }
            Err(err) => {
                if !self.stop_on_protocol_error(RequestError::of(&err)) {
                    self.enter_reconnect(err.to_string());
                }
            }
        }
    }

    pub(super) async fn fetch_chunk(&mut self, pos: ChunkPos, force_emit: bool) {
        let now = Instant::now();
        if self.is_cooled_down(pos, now) {
            return;
        }
        self.cooldowns.remove(&pos);
        if !self.views.contains_key(&pos) {
            if let Err(e) = self.client.prepare_chunk(self.cfg.mode, pos).await {
                if self.recover_dimension(RequestError::of(&e)).await {
                    return;
                }
                self.record_chunk_cooldown(pos, RequestError::of(&e));
                return;
            }
        }
        if self.scene_op.load(Ordering::Relaxed) == u64::MAX {
            self.connected = false;
            self.next_retry_at = None;
            self.emit(SessionEvent::StateChanged(SessionState::Disconnected {
                reason: "scene operation numbers exhausted".into(),
            }));
            return;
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
        // 同一区块后台那份更早发出的回复不能盖掉这一份。
        self.stop_fetching(pos);
        let again = result
            .as_ref()
            .ok()
            .filter(|(_, how, _)| force_emit && *how == Transfer::Unchanged)
            .map(|(_, _, view)| view.clone());
        self.install(pos, result.map(|(_, how, view)| (how, view)))
            .await;
        if let Some(view) = again {
            self.emit_chunk_updated(pos, &view);
        }
    }

    pub(super) async fn sync_chunks(&mut self) {
        if let Some(actors) = &mut self.actors {
            if actors.tick(&self.client, &self.cfg).await {
                self.recover_dimension(Some(RequestError::StaleDimension))
                    .await;
            }
        }
        for pos in std::mem::take(&mut self.collision) {
            if !self.views.contains_key(&pos) && self.connected {
                self.fetch_chunk(pos, true).await;
            }
            if !self.views.contains_key(&pos) {
                self.collision.insert(pos);
            }
        }
        self.cooldowns
            .retain(|_, (until, _)| *until > Instant::now());
        self.install_fetched().await;
        if self.connected && self.last_sync_at.elapsed() >= SYNC_INTERVAL {
            self.last_sync_at = Instant::now();
            self.refresh_loaded();
            self.start_polls(true);
        } else if self.connected {
            self.start_polls(false);
        }
    }
}
