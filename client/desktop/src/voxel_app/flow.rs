//! 体素局窗口循环的输入采样、鼠标捕获和界面动作。

use super::{Instant, Play};
use mw_ui::UiAction;
use winit::{event_loop::ActiveEventLoop, window::CursorGrabMode};

impl Play {
    pub(super) fn grab(&mut self, on: bool) {
        self.locked = on
            && self
                .window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined))
                .is_ok();
        if !self.locked {
            let _ = self.window.set_cursor_grab(CursorGrabMode::None);
        }
        self.window.set_cursor_visible(!self.locked);
        self.attack = false;
        self.using = false;
        if !self.locked {
            self.pad.reset_latch();
            // 失去捕获时松开的键收不到，清掉才不会松键后继续走。
            self.keys.clear();
            self.sprint_tap = false;
            self.ctrl = [false; 2];
            self.overlay.show_players = false;
        }
    }

    /// 设置立刻落盘，失败只记日志。
    pub(super) fn save_settings_now(&mut self) {
        if let Err(e) = crate::storage::save_settings(&self.vui.ui.ui.settings) {
            eprintln!("{e}");
        }
    }

    /// F11：窗口与无边框全屏互换。
    pub(super) fn toggle_fullscreen(&mut self) {
        let full = self.window.fullscreen().is_some();
        self.window
            .set_fullscreen((!full).then_some(winit::window::Fullscreen::Borderless(None)));
    }

    pub(super) fn on_focus(&mut self, focused: bool) {
        self.overlay.sfx.set_focused(focused);
        if !focused {
            self.grab(false);
            self.pad.reset();
        }
    }

    /// 界面打开时释放鼠标，关闭后重新捕获；设置落盘；退出前存档。
    pub(super) fn ui_action(&mut self, events: &ActiveEventLoop, action: UiAction) {
        #[cfg(feature = "vault")]
        self.vui.vault_action(&mut self.game, &action);
        match action {
            UiAction::Opened => self.grab(false),
            UiAction::Closed => {
                self.last = Instant::now();
                self.grab(true);
                self.save_settings_now();
            }
            UiAction::SaveGame => self.save(),
            UiAction::QuitToTitle => {
                self.save_on_exit();
                self.leave = true;
            }
            UiAction::ExitGame => {
                self.save_on_exit();
                events.exit();
            }
            #[cfg(feature = "factory")]
            UiAction::ApplyTag(c) => {
                let note = self.vui.apply_tag(&mut self.game, c);
                self.notice = (note, Instant::now() + std::time::Duration::from_secs(3));
            }
            #[cfg(not(feature = "factory"))]
            UiAction::ApplyTag(_) => {}
            // 库网终端的动作在 `VoxelUi::vault_action` 里处理。
            UiAction::VaultQuery(_) | UiAction::VaultTake { .. } | UiAction::VaultPutHeld => {}
            UiAction::SettingsChanged(_) => self.apply_settings(),
            UiAction::Drop(stack) => self.game.throw_stack(stack),
        }
    }

    /// C 键切换模式。生存模式没有作弊权限时和 `/gamemode` 一样被拒绝。
    pub(super) fn toggle_mode_key(&mut self) {
        let creative = self.vui.ui.mode() == crate::survival::Mode::Creative;
        let text = if self.overlay.may_cheat(creative) {
            self.vui.ui.toggle_mode().map_or_else(
                |e| e,
                |m| {
                    let name = mw_ui::i18n::tr(m.label_key());
                    mw_ui::i18n::tr_args("desk.flow.mode_named", &[("mode", &name)])
                },
            )
        } else {
            mw_ui::i18n::tr("desk.flow.survival_needs_cheats")
        };
        self.notice = (text, Instant::now() + std::time::Duration::from_secs(3));
    }

    pub(super) fn save(&mut self) {
        if self.net.is_some() {
            return;
        }
        if let Err(e) = self.game.save() {
            eprintln!("存档失败：{e}");
        }
        self.vui.save();
        self.overlay.save();
        self.overlay.save_vitals(&self.game);
    }

    /// 正常退出世界时存档并尽力创建一次滚动备份，失败只记日志不阻塞退出。
    pub(super) fn save_on_exit(&mut self) {
        if let Some(session) = &self.net {
            session.disconnect();
            return;
        }
        self.save();
        let Some(dir) = self.world.as_deref() else {
            return;
        };
        let stamp = crate::storage::unique_backup_stamp(dir, "b");
        if let Err(e) = mw_save::backup::create_backup(dir, stamp, 5) {
            eprintln!("自动备份失败：{e}");
        }
    }

    /// 渲染用的相机位置和朝向：F5 的第三人称视角在这里换算，射线与交互不受影响。
    pub(super) fn camera_view(&self, out: &mw_play::FrameOutput) -> (glam::Vec3, glam::Vec3) {
        let forward = self.game.player().look.direction();
        self.game
            .render_view(self.overlay.view, out.camera.eye, forward)
    }

    /// 本帧叠在画面上的标记：准星线框和裂纹，加上 F3 调试层与第三人称身体。
    pub(super) fn frame_marks(&self, out: &mw_play::FrameOutput) -> Vec<mw_scene::scene::Cube> {
        use crate::debug_marks as dm;
        let mut marks = super::view::marks(out);
        let player = self.game.player();
        let (feet, cfg) = (player.body.pos, &player.cfg);
        if self.overlay.view != mw_player::ViewMode::First {
            marks.extend(dm::body(feet, cfg.radius, cfg.height));
        }
        if self.overlay.debug && self.overlay.show_chunks {
            marks.extend(dm::chunk_borders(feet));
        }
        if self.overlay.debug && self.overlay.show_hitbox {
            let eye = player.body.eye_height;
            marks.extend(dm::hitbox(feet, cfg.radius, cfg.height, eye));
        }
        marks
    }

    /// 把帧率和 F3 面板的世界信息行交给 HUD。
    pub(super) fn finish_hud(
        &self,
        hud: &mut crate::overlay::HudInfo<'_>,
        out: &mw_play::FrameOutput,
    ) {
        use mw_ui::i18n::{tr, tr_args};
        self.show_fps(hud);
        hud.prompt_hint = Some(mw_ui::hud_hint(
            self.pad.prompt_mode(),
            &self.vui.ui.ui.settings.keys,
            &self.vui.ui.ui.settings.pad_binds,
        ));
        if !self.overlay.debug {
            return;
        }
        hud.extra
            .push(super::status::threads_line(&self.game, self.thread_auto));
        if let Some(vs) = self.gpu.voxel_stats() {
            hud.extra.push(super::status::render_stats_line(vs));
        }
        let view = match self.overlay.view {
            mw_player::ViewMode::First => "desk.flow.view_first",
            mw_player::ViewMode::Back => "desk.flow.view_back",
            mw_player::ViewMode::Front => "desk.flow.view_front",
        };
        let view = tr(view);
        hud.extra
            .push(tr_args("desk.flow.view_line", &[("view", &view)]));
        let head = self.game.player().camera().eye.floor().as_ivec3();
        if let Some(l) = self.game.light_at(head) {
            let (sky, block) = (l.sky.to_string(), l.block.to_string());
            hud.extra.push(tr_args(
                "desk.flow.light_line",
                &[("sky", &sky), ("block", &block)],
            ));
        }
        if let Some(biome) = self.game.biome_name_at(head) {
            hud.extra
                .push(tr_args("desk.flow.biome_line", &[("biome", biome)]));
        }
        let phase_key = if self.overlay.clock.is_day() {
            "desk.hud.day"
        } else {
            "desk.hud.night"
        };
        let (weather, phase) = (self.game.weather_id(), tr(phase_key));
        hud.extra.push(tr_args(
            "desk.flow.env_line",
            &[("weather", &weather), ("phase", &phase)],
        ));
        if let Some(hit) = out.target {
            let name = self.game.block_name_at(hit.cell).unwrap_or_default();
            let c = hit.cell;
            let (x, y, z) = (c.x.to_string(), c.y.to_string(), c.z.to_string());
            let args = [("name", name.as_str()), ("x", &x), ("y", &y), ("z", &z)];
            hud.extra.push(tr_args("desk.flow.target_line", &args));
        }
        let (chunks, hitbox) = (on(self.overlay.show_chunks), on(self.overlay.show_hitbox));
        hud.extra.push(tr_args(
            "desk.flow.debug_keys",
            &[("chunks", &chunks), ("hitbox", &hitbox)],
        ));
    }
}

fn on(v: bool) -> String {
    mw_ui::i18n::tr(if v { "desk.flow.on" } else { "desk.flow.off" })
}
