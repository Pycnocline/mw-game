//! 逐帧收取联机事件，分派给场景、背包、窗口和提示。

use super::{Play, LOADED_SYNC_INTERVAL};
use crate::voxel_app::players::correct;
use mw_net::{CommandFailure, SessionEvent, SessionState};
use mw_play::Tell;
use mw_ui::i18n::{tr, tr_args};
use std::time::Instant;

impl Play {
    pub(in crate::voxel_app) fn poll_remote(&mut self) {
        self.tend_host();
        let Some(session) = self.net.as_ref() else {
            return;
        };
        for ev in session.poll_events() {
            match ev {
                SessionEvent::HandshakeAccepted { .. } => {}
                SessionEvent::HandshakeRejected { mismatch, .. } => {
                    let msg = tr_args(
                        "desk.net.handshake_rejected",
                        &[("error", &mismatch.to_string())],
                    );
                    self.apply_net_state(SessionState::Disconnected {
                        reason: msg.clone(),
                    });
                    self.push_notice(msg);
                }
                SessionEvent::StateChanged(state) => self.apply_net_state(state),
                SessionEvent::Spawn { feet } => {
                    self.game.set_remote_sim_cap(
                        self.net
                            .as_ref()
                            .and_then(|s| s.server_sim_distance())
                            .map(u32::from),
                    );
                    self.game.apply_remote_spawn(feet);
                    self.on_server_limits();
                }
                SessionEvent::ChunkUpdated {
                    pos,
                    revision,
                    chunk,
                    drops,
                    spectacles,
                } => {
                    self.game.set_remote_spectacles(pos, spectacles);
                    self.install_scene(pos, revision, chunk, drops)
                }
                SessionEvent::ActorDeaths(deaths) => self.game.note_remote_deaths(&deaths),
                SessionEvent::Wildlife(view) => self.install_wildlife(view),
                SessionEvent::ChunkRevoked { pos } => self.game.revoke_remote_scene(pos),
                SessionEvent::DimensionChanged { scope } => {
                    // 流式加载、网格、远端生物与预测随旧维度作废；其他玩家的可见集合属于旧维度。活动维度标识更新后，叠加层下一帧换到新维度的小地图与路标。
                    self.game.enter_remote_dimension(&scope.dim);
                    self.peers.dimension_changed();
                }
                SessionEvent::Presence {
                    correction,
                    players,
                    received,
                    ..
                } => {
                    if let (Some(c), Some(session)) = (&correction, &self.net) {
                        correct(&mut self.game, session, c);
                    }
                    self.peers.apply(&self.game, players, received);
                }
                SessionEvent::Held(list) => self.peers.hold(list),
                SessionEvent::Helm(tell) => self.game.apply_helm(&tell),
                SessionEvent::Vehicles(frame) => self.install_vehicles(&frame),
                #[cfg(feature = "factory")]
                SessionEvent::Motions(told) => self.game.tell_motions(&told),
                SessionEvent::Roster { revision, players } => {
                    self.remote_inv.chest_dirty |= self
                        .game
                        .remote_vacuum_publication(revision, self.vui.open_box_pos());
                    let ids = players.into_iter().map(|p| p.id.0).collect();
                    self.overlay.set_net_roster(revision, ids);
                }
                SessionEvent::Inventory { creative, data, .. } => {
                    self.remote_inv.offer(creative, data)
                }
                SessionEvent::Village(data) => self.game.adopt_village(&data),
                SessionEvent::ChestContents { pos, data, .. } => {
                    let pos = mw_world::BlockPos::new(pos[0], pos[1], pos[2]);
                    let shown = self.vui.open_box_pos();
                    let inv = &mut self.remote_inv;
                    if inv.looked_arrived(&mut self.game, pos, shown, data.as_deref()) {
                        continue;
                    }
                    let Some(open) = self.remote_inv.chest_arrived(pos, self.vui.open_box_pos())
                    else {
                        continue;
                    };
                    let Some(data) = data.or_else(|| self.game.is_disposal(pos).then(Vec::new))
                    else {
                        self.vui.close_lock_target([pos.x, pos.y, pos.z]);
                        self.push_notice(tr("desk.net.chest_gone"));
                        continue;
                    };
                    if let Err(e) = self
                        .vui
                        .adopt_remote_chest(&mut self.game, pos, &data, open)
                    {
                        self.push_notice(tr_args("desk.net.chest_failed", &[("error", &e)]));
                    }
                }
                SessionEvent::DeckBlocks { space, change } => {
                    let done = match &change {
                        mw_net::DeckChange::Whole(all) => {
                            self.game.apply_remote_deck_blocks(space, all)
                        }
                        mw_net::DeckChange::Cells(cells) => {
                            self.game.apply_remote_deck_cells(space, cells)
                        }
                    };
                    if let Err(e) = done {
                        eprintln!("{space} 号环的方块读不出：{e}");
                    }
                }
                SessionEvent::Decks { list, received } => {
                    let decks = mw_play::RemoteDecks {
                        now_ms: list.now_ms,
                        received,
                        rings: list.rings.into_iter().map(|r| (r.key, r.note)).collect(),
                        forges: list.forges,
                    };
                    if let Err(e) = self.game.apply_remote_decks(&decks) {
                        eprintln!("附近的环放不上：{e}");
                    }
                }
                #[cfg(feature = "factory")]
                SessionEvent::PipeCargo(marks) => self.game.set_remote_marks(marks),
                #[cfg(feature = "factory")]
                SessionEvent::MachineContents { pos, data, .. } => {
                    let inv = &self.remote_inv;
                    inv.note_looked_machine(&mut self.game, pos, data.as_deref());
                    let bytes = data.as_deref().unwrap_or_default();
                    if !self.game.apply_remote_casting(pos, bytes) {
                        self.on_machine_contents(pos, data)
                    }
                }
                #[cfg(feature = "factory")]
                SessionEvent::MachineQueryFailed { pos, error } => {
                    let open = self.vui.open_machine_pos();
                    if !self.remote_inv.only_looked(pos, open) {
                        self.on_machine_failed(pos, &error)
                    }
                }
                #[cfg(feature = "vault")]
                ev @ (SessionEvent::VaultContents { .. }
                | SessionEvent::VaultQueryFailed { .. }) => self.on_vault_event(ev),
                SessionEvent::ChestQueryFailed { pos, error } => {
                    let at = mw_world::BlockPos::new(pos[0], pos[1], pos[2]);
                    let shown = self.vui.open_box_pos();
                    let inv = &mut self.remote_inv;
                    if inv.looked_arrived(&mut self.game, at, shown, None) {
                        continue;
                    }
                    self.vui.close_lock_target(pos);
                    self.remote_inv
                        .chest_failed(mw_world::BlockPos::new(pos[0], pos[1], pos[2]));
                    self.push_notice(tr_args("desk.net.chest_failed", &[("error", &error)]));
                }
                SessionEvent::CommandAck {
                    prediction,
                    receipt,
                    ..
                } => self.on_command_ack(prediction, receipt.placements),
                SessionEvent::CommandErr {
                    prediction,
                    failure,
                    error,
                    ..
                } => {
                    // 背包与拾取没有画面预测；抢拾失败很常见，不打扰玩家。
                    // 进食、开门、睡觉被拒时说明原因。
                    let tell = self.remote_inv.take_tell(prediction);
                    self.game.remote_refused(tell);
                    if self.remote_inv.settle(prediction) {
                        // 右键没有处理者的方块也会发使用命令，被拒是常事，不提示。
                        if !matches!(tell, Tell::Quiet | Tell::Use) {
                            self.push_notice(tr_args("desk.net.cmd_err", &[("error", &error)]));
                        }
                        continue;
                    }
                    match failure {
                        CommandFailure::NotSent | CommandFailure::NotExecuted => {
                            self.game.reject_remote_edit(prediction.0)
                        }
                        CommandFailure::Unknown => self.game.await_remote_snapshot(prediction.0),
                    }
                    self.push_notice(tr_args("desk.net.cmd_err", &[("error", &error)]));
                }
                SessionEvent::Died { relic, cause, .. } => self.on_remote_death(relic, cause),
                SessionEvent::Vitals { text } => self.game.apply_remote_status(&text),
                other => self.handle_remote_chat_event(other),
            }
        }
        self.peers.send(&self.game, self.net.as_ref());
        self.ask_vehicles();
        #[cfg(feature = "factory")]
        self.ask_motions();
        if self.last_loaded_sync.elapsed() >= LOADED_SYNC_INTERVAL {
            self.last_loaded_sync = Instant::now();
            let loaded = self.game.loaded_chunks();
            if let Some(session) = &self.net {
                session.set_loaded_chunks(loaded);
            }
        }
    }
}
