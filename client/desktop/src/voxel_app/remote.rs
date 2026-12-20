//! 远程联机接入、进服前必需玩法包握手、事件收取与操作转发。票据只交给联机包，日志与错误消息不可包含票据。

mod connect;

pub(super) use connect::parse_connect;

use super::{gamepad, pacing, shell::Shell, Play};
use crate::{overlay::NetAction, overlay::NetBadgeKind, overlay::NetHudState, overlay::Overlay};
use crate::{voxel_ui::VoxelUi, voxel_view as view};
use glam::{IVec3, Vec2, Vec3};
use mw_net::{
    negotiate_server_packs, NetSession, RemoteChunkSource, RemoteConfig, SessionCmd, SessionEvent,
    SessionState, Transport,
};
use mw_play::{pack_config_from_requirements, FrameOutput, VoxelGame};
use mw_player::MiningEvent;
use mw_ui::i18n::{tr, tr_args};
use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

const LOADED_SYNC_INTERVAL: Duration = Duration::from_millis(250);

impl Play {
    #[allow(clippy::result_large_err)] // 失败时原样归还窗口外壳以返回标题界面
    pub(super) fn open_remote(
        mut shell: Shell,
        mut cfg: RemoteConfig,
        high: bool,
    ) -> Result<Self, (Shell, String)> {
        let settings = crate::storage::load_settings().0;
        let (budget, view_cfg) = pacing::requested_view(&settings);
        let radius_h = view_cfg.radius_h;
        let setup = (|| -> Result<_, String> {
            let appearance = crate::voxel_pack::pack_dir()
                .and_then(|p| p.file_name().and_then(|n| n.to_str()).map(str::to_owned));
            // 进服前先完成必需玩法包清单握手，再按服务端权威清单构造客户端配置。
            let (_transport, server_req) = negotiate_server_packs(&cfg, appearance.as_deref())?;
            let pack_cfg = pack_config_from_requirements(&server_req)?;
            cfg.expected_packs = server_req;
            cfg.appearance_pack = appearance;

            let (models, problems) = crate::voxel_pack::models();
            problems.iter().for_each(|p| eprintln!("{p}"));
            let (source, req_rx) = RemoteChunkSource::pair();
            let game = VoxelGame::open_remote_with_budget(
                &models,
                source.clone(),
                Vec3::new(0.5, 6.0, 0.5),
                view_cfg,
                pack_cfg,
                budget,
            )?;
            let mut overlay = Overlay::new(None);
            overlay.start_audio(crate::voxel_pack::pack_dir());
            overlay.net = Some(NetHudState::connecting());
            let vui = VoxelUi::in_world(&game, None)?;
            for line in view::enable(
                &mut shell.gpu,
                &game.tile_blocks(),
                &game.tile_names(),
                high,
            )? {
                eprintln!("{line}");
            }
            let session = NetSession::connect_with_source(cfg, game.registry_arc(), source, req_rx);
            Ok((game, overlay, vui, session))
        })();
        let (game, overlay, vui, session) = match setup {
            Ok(ready) => ready,
            Err(e) => return Err((shell, e)),
        };
        view::fit_fog(&mut shell.gpu, radius_h);
        let Shell { window, gui, gpu } = shell;
        window.request_redraw();
        let now = Instant::now();
        let mut play = Self {
            window,
            gui,
            gpu,
            world: None,
            game,
            vui,
            notices: mw_ui::NoticeQueue::new(),
            keys: HashSet::new(),
            last: now,
            next_frame: now,
            frame_ms: 0.,
            fps: 0.,
            present: String::new(),
            start: now,
            locked: false,
            mouse: Vec2::ZERO,
            scroll: 0,
            slot: None,
            attack: false,
            shot: false,
            pick: false,
            using: false,
            use_pressed: false,
            holding: String::new(),
            overlay,
            free: false,
            ime: false,
            sprint_tap: false,
            ctrl: [false; 2],
            preedit: false,
            cursor: (0., 0.),
            left_down: false,
            leave: false,
            pad: gamepad::GamepadInput::new(),
            pad_ui: Vec::new(),
            net: Some(session),
            last_loaded_sync: now - LOADED_SYNC_INTERVAL,
            thread_auto: settings.thread_auto,
        };
        crate::diag::set_world_meta("remote", false, play.game.enabled_modules());
        play.notices.extend(play.vui.take_notices(), now);
        play.init_settings();
        Ok(play)
    }

    pub(super) fn poll_remote(&mut self) {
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
                    self.overlay.set_net_status(
                        NetBadgeKind::Disconnected,
                        tr("desk.net.disconnected"),
                        Some(msg.clone()),
                        true,
                    );
                    self.push_notice(msg);
                    self.grab(false);
                }
                SessionEvent::StateChanged(state) => self.apply_net_state(state),
                SessionEvent::ChunkUpdated { pos, chunk, .. } => {
                    self.game.apply_remote_chunk(pos, chunk);
                }
                SessionEvent::Roster { revision, players } => {
                    let ids = players.into_iter().map(|p| p.id.0).collect();
                    self.overlay.set_net_roster(revision, ids);
                }
                SessionEvent::CommandAck { .. } => {}
                SessionEvent::CommandErr { error, .. } => {
                    self.push_notice(tr_args("desk.net.cmd_err", &[("error", &error)]));
                }
                other => self.handle_remote_chat_event(other),
            }
        }
        if self.last_loaded_sync.elapsed() >= LOADED_SYNC_INTERVAL {
            self.last_loaded_sync = Instant::now();
            let loaded = self.game.loaded_chunks();
            if let Some(session) = &self.net {
                session.set_loaded_chunks(loaded);
            }
        }
    }

    fn apply_net_state(&mut self, state: SessionState) {
        match state {
            SessionState::Connecting => {
                self.overlay.set_net_status(
                    NetBadgeKind::Connecting,
                    tr("desk.net.connecting"),
                    None,
                    false,
                );
            }
            SessionState::Connected { transport, rtt_ms } => {
                let name = match transport {
                    Transport::Quic => "QUIC",
                    Transport::Tcp => "TCP",
                };
                self.overlay.set_net_status(
                    NetBadgeKind::Connected,
                    tr_args(
                        "desk.net.connected",
                        &[("transport", name), ("rtt", &rtt_ms.to_string())],
                    ),
                    None,
                    false,
                );
            }
            SessionState::Reconnecting {
                attempt,
                backoff_ms,
                last_error,
            } => {
                let badge = tr_args(
                    "desk.net.reconnecting",
                    &[("attempt", &attempt.to_string())],
                );
                let detail = tr_args(
                    "desk.net.modal_attempt",
                    &[
                        ("attempt", &attempt.to_string()),
                        ("backoff", &backoff_ms.to_string()),
                        ("error", &last_error),
                    ],
                );
                self.overlay
                    .set_net_status(NetBadgeKind::Reconnecting, badge, Some(detail), true);
                self.grab(false);
            }
            SessionState::Disconnected { reason } => {
                self.overlay.set_net_status(
                    NetBadgeKind::Disconnected,
                    tr("desk.net.disconnected"),
                    Some(reason),
                    true,
                );
                self.grab(false);
            }
        }
    }

    pub(super) fn forward_remote_edit(&self, out: &FrameOutput) {
        let Some(session) = &self.net else {
            return;
        };
        if let Some(pos) = out.placed {
            if let Some(block) = self.game.block_name_at(IVec3::new(pos.x, pos.y, pos.z)) {
                session.send(SessionCmd::PlaceBlock {
                    pos: [pos.x, pos.y, pos.z],
                    block,
                });
            }
        }
        if let MiningEvent::Break(cell) = out.mining {
            session.send(SessionCmd::BreakBlock {
                pos: [cell.x, cell.y, cell.z],
            });
        }
    }

    pub(super) fn handle_net_action(&mut self, action: NetAction) {
        match action {
            NetAction::Reconnect => {
                if let Some(session) = &self.net {
                    session.reconnect();
                }
            }
            NetAction::ReturnToTitle => {
                if let Some(session) = &self.net {
                    session.disconnect();
                }
                self.leave = true;
            }
        }
    }
}
