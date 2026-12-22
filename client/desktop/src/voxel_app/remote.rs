//! 远程联机接入、进服前必需玩法包握手、事件收取与操作转发。票据只交给联机包，日志与错误消息不可包含票据。

mod ack;
mod connect;

pub(super) use connect::parse_connect;

use super::{gamepad, pacing, shell::Shell, Play};
use crate::{overlay::NetAction, overlay::NetHudState, overlay::Overlay};
use crate::{voxel_ui::VoxelUi, voxel_view as view};
use glam::{Vec2, Vec3};
use mw_net::{
    negotiate_server_packs, CommandFailure, NetSession, RemoteChunkSource, RemoteConfig,
    SessionCmd, SessionEvent, SessionState,
};
use mw_play::{pack_config_from_requirements, Tell, VoxelGame};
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
        tier: mw_graphics::voxel::pack::Tier,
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
                Vec3::ZERO,
                view_cfg,
                pack_cfg,
                budget,
            )?;
            let mut overlay = Overlay::new(None);
            overlay.start_audio(crate::voxel_pack::pack_dir());
            overlay.net = Some(NetHudState::connecting());
            let vui = VoxelUi::in_world(&game)?;
            let shaders =
                super::shaders::Shaders::start(&mut shell.gpu, &game, tier, settings.shaders)?;
            let session = NetSession::connect_with_source(cfg, game.registry_arc(), source, req_rx);
            Ok((game, overlay, vui, shaders, session))
        })();
        let (game, overlay, vui, shaders, session) = match setup {
            Ok(ready) => ready,
            Err(e) => return Err((shell, e)),
        };
        view::fit_fog(&mut shell.gpu, radius_h);
        let (window, gui, gpu, pacer) = shell.into_parts();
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
            pacer,
            display: Default::default(),
            present: String::new(),
            shaders,
            weather: Default::default(),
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
            input: Default::default(),
            looked_at: None,
            extensions: crate::extensions::build(),
            interact_item: None,
            preedit: false,
            cursor: (0., 0.),
            left_down: false,
            leave: false,
            pad: gamepad::GamepadInput::new(),
            pad_ui: Vec::new(),
            net: Some(session),
            peers: Default::default(),
            last_loaded_sync: now - LOADED_SYNC_INTERVAL,
            remote_inv: Default::default(),
            thread_auto: settings.thread_auto,
            ready: None,
            immediate: true,
            command: Default::default(),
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
                    self.apply_net_state(SessionState::Disconnected {
                        reason: msg.clone(),
                    });
                    self.push_notice(msg);
                }
                SessionEvent::StateChanged(state) => self.apply_net_state(state),
                SessionEvent::Spawn { feet } => self.game.apply_remote_spawn(feet),
                SessionEvent::ChunkUpdated {
                    pos,
                    revision,
                    chunk,
                    drops,
                } => self.install_scene(pos, revision, chunk, drops),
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
                } => {
                    self.peers
                        .apply(&mut self.game, correction, players, received);
                }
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
                SessionEvent::ChestContents { pos, data, .. } => {
                    let pos = mw_world::BlockPos::new(pos[0], pos[1], pos[2]);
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
                #[cfg(feature = "factory")]
                SessionEvent::PipeCargo(cargo, faces) => self.game.set_remote_marks(cargo, faces),
                #[cfg(feature = "factory")]
                SessionEvent::MachineContents { pos, data, .. } => {
                    self.on_machine_contents(pos, data)
                }
                #[cfg(feature = "factory")]
                SessionEvent::MachineQueryFailed { pos, error } => {
                    self.on_machine_failed(pos, &error)
                }
                #[cfg(feature = "vault")]
                ev @ (SessionEvent::VaultContents { .. }
                | SessionEvent::VaultQueryFailed { .. }) => self.on_vault_event(ev),
                SessionEvent::ChestQueryFailed { pos, error } => {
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
                    if tell == Tell::Respawn {
                        self.game.remote_respawn_refused();
                    }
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
        if self.last_loaded_sync.elapsed() >= LOADED_SYNC_INTERVAL {
            self.last_loaded_sync = Instant::now();
            let loaded = self.game.loaded_chunks();
            if let Some(session) = &self.net {
                session.set_loaded_chunks(loaded);
            }
        }
    }

    pub(super) fn forward_remote_edit(&mut self) {
        let Some(session) = &self.net else { return };
        self.game.send_remote_edits(|pos, block, click| {
            let pos = [pos.x, pos.y, pos.z];
            let cmd = if block == "base:air" {
                SessionCmd::BreakBlock { pos }
            } else if let Some(click) = click {
                // 带朝向的放置：服务端按被点的面和放置环境选楼梯、台阶、朝向方块的变体。
                SessionCmd::UseBlock {
                    pos: click.pos,
                    face: click.face,
                    look: click.look,
                }
            } else {
                SessionCmd::PlaceBlock {
                    pos,
                    block: block.to_owned(),
                }
            };
            session.send(cmd).map(|key| key.0)
        });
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
