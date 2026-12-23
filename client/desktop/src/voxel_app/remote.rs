//! 远程联机接入、进服前必需玩法包握手、事件收取与操作转发。凭证只交给联机包，日志与错误消息不可包含密码或凭证。

mod ack;
mod login;
mod poll;
mod vehicles;

pub(super) use login::{enter, last_login, server_modes};

use super::{gamepad, pacing, shell::Shell, Play};
use crate::overlay::{NetAction, NetHudState, Overlay};
use crate::{voxel_ui::VoxelUi, voxel_view as view};
use glam::{Vec2, Vec3};
use mw_net::{negotiate_server_packs, NetSession, RemoteChunkSource, RemoteConfig, SessionCmd};
use mw_play::{pack_config_from_requirements, VoxelGame};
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
            let pack = crate::voxel_pack::pack_dir();
            // 默认设备沿用 `start_audio`（等价 `start_audio_with_device(pack, None)`），避免改动 PR #2905 占用的 `overlay/mod.rs`。
            match settings.output_device.as_deref() {
                Some(dev) => overlay.start_audio_with_device(pack, Some(dev)),
                None => overlay.start_audio(pack),
            }
            overlay.net = Some(NetHudState::connecting());
            let vui = VoxelUi::in_world(&game)?;
            let shaders =
                super::shaders::Shaders::start(&mut shell.gpu, &game, tier, settings.shaders)?;
            let session = NetSession::connect_with_source(cfg, game.registry_arc(), source, req_rx);
            Ok((game, overlay, vui, shaders, session))
        })();
        let (game, mut overlay, vui, shaders, session) = match setup {
            Ok(ready) => ready,
            Err(e) => return Err((shell, e)),
        };
        view::fit_fog(&mut shell.gpu, radius_h);
        let (window, gui, gpu, pacer, _shell_sfx) = shell.into_parts_with_sfx();
        overlay.sfx.apply_settings(&settings);
        let focused = window.has_focus();
        overlay.sfx.set_focused(focused);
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
            generation: Default::default(),
            weather: Default::default(),
            particles: Default::default(),
            blasts: Default::default(),
            moving: Default::default(),
            hand: Default::default(),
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
            cursor_state: super::cursor::CursorState::new(focused),
            ime: false,
            sprint_tap: false,
            input: Default::default(),
            looked_at: None,
            extensions: crate::extensions::build(),
            interact_item: None,
            preedit: false,
            touch: Default::default(),
            cursor: (0., 0.),
            left_down: false,
            leave: false,
            perf: false,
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
        play.sync_cursor();
        Ok(play)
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
                self.overlay.sfx.play_ui(mw_ui::UiSound::Click);
                if let Some(session) = &self.net {
                    session.reconnect();
                }
            }
            NetAction::ReturnToTitle => {
                self.overlay.sfx.play_ui(mw_ui::UiSound::Back);
                if let Some(session) = &self.net {
                    session.disconnect();
                }
                self.leave = true;
            }
        }
    }
}
