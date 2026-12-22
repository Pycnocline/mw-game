//! 体素局窗口循环的输入采样、鼠标捕获和界面动作。

use super::{Instant, Play};
use mw_ui::UiAction;
use winit::{event_loop::ActiveEventLoop, keyboard::KeyCode as Key, window::CursorGrabMode};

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
            self.input.clear();
            self.overlay.show_players = false;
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
            UiAction::Dispose { recover } => self.vui.apply_disposal(&mut self.game, recover),
            UiAction::Casting(cmd) => self.vui.apply_casting(&mut self.game, cmd),
            UiAction::RunAction(id) => self.run_action(&id),
            UiAction::WheelChanged(_) => self.save_settings_now(),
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
                self.push_notice(note);
            }
            #[cfg(not(feature = "factory"))]
            UiAction::ApplyTag(_) => {}
            #[cfg(feature = "factory")]
            UiAction::ApplyLists(c) => {
                let note = self.vui.apply_lists(&mut self.game, c);
                self.push_notice(note);
            }
            #[cfg(not(feature = "factory"))]
            UiAction::ApplyLists(_) => {}
            #[cfg(feature = "factory")]
            UiAction::ApplyForm(c) => {
                let note = self.vui.apply_form(&mut self.game, c);
                self.push_notice(note);
            }
            #[cfg(not(feature = "factory"))]
            UiAction::ApplyForm(_) => {}
            #[cfg(feature = "factory")]
            UiAction::SitePress(i) => {
                if let Some(note) = self.vui.press_site(&mut self.game, i) {
                    self.push_notice(note);
                }
            }
            #[cfg(not(feature = "factory"))]
            UiAction::SitePress(_) => {}
            #[cfg(feature = "factory")]
            UiAction::ApplyRoute(c) => {
                let note = self.vui.apply_route(&mut self.game, c);
                self.push_notice(note);
            }
            #[cfg(not(feature = "factory"))]
            UiAction::ApplyRoute(_) => {}
            #[cfg(feature = "factory")]
            UiAction::Frequency { pos, spec } => {
                if !self.vui.apply_frequency(&mut self.game, pos, spec) {
                    self.push_notice(mw_ui::i18n::tr("ui.freq.failed"));
                }
            }
            #[cfg(not(feature = "factory"))]
            UiAction::Frequency { .. } => {}
            // 库网终端的动作在 `VoxelUi::vault_action` 里处理。
            UiAction::VaultQuery(_)
            | UiAction::VaultTake { .. }
            | UiAction::VaultPutHeld
            | UiAction::VaultPattern(_)
            | UiAction::VaultCraft { .. }
            | UiAction::PatternEdit(_)
            | UiAction::PatternWrite(_)
            | UiAction::PatternTake { .. }
            | UiAction::PatternPut { .. }
            | UiAction::OrderOpen { .. }
            | UiAction::OrderJobs
            | UiAction::OrderPlan { .. }
            | UiAction::OrderKeep { .. }
            | UiAction::OrderStart { .. }
            | UiAction::OrderCancel { .. }
            | UiAction::DriveEject { .. }
            | UiAction::DriveInsert { .. }
            | UiAction::CabinetClick { .. } => {}
            UiAction::SettingsChanged(_) => self.apply_settings(),
            #[cfg(feature = "lab")]
            UiAction::ToggleLab(row, on) => {
                crate::lab::toggle(row, on, &mut self.gpu, &self.game);
                self.vui.ui.ui.set_lab(crate::lab::rows());
            }
            #[cfg(not(feature = "lab"))]
            UiAction::ToggleLab(..) => {}
            #[cfg(feature = "lab")]
            UiAction::LabBench => {
                let size = self.window.inner_size();
                match crate::lab::bench::launch([size.width, size.height]) {
                    Ok(()) => {
                        self.save_on_exit();
                        events.exit();
                    }
                    Err(e) => self.push_notice(e),
                }
            }
            #[cfg(not(feature = "lab"))]
            UiAction::LabBench => {}
            // 单机里经窗口动作丢出的那一堆已经排了 `Throw` 请求，不再直接丢一次；
            // 联机时物品在服务端，丢出由 `Throw` 命令完成，本机不生成掉落。
            UiAction::Drop(stack) => {
                if self.net.is_none() && !self.vui.swallow_drop(stack) {
                    self.game.throw_stack(stack)
                }
            }
        }
    }

    /// C 键切换模式。生存模式没有作弊权限时和 `/gamemode` 一样被拒绝；联机模式下禁改本地模式。
    pub(super) fn toggle_mode_key(&mut self) {
        if self.net.is_some() {
            self.push_notice(mw_ui::i18n::tr_args(
                "desk.net.cmd_unsupported",
                &[("cmd", "gamemode")],
            ));
            return;
        }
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
        self.push_notice(text);
    }

    /// 渲染用的相机位置和朝向：F5 的第三人称视角在这里换算，射线与交互不受影响。
    pub(super) fn camera_view(&self, out: &mw_play::FrameOutput) -> (glam::Vec3, glam::Vec3) {
        if let Some(view) = self.command.camera() {
            return view;
        }
        let forward = self.game.player().look.direction();
        self.game
            .render_view(self.overlay.view, out.camera.eye, forward)
    }

    /// 本帧叠在画面上的标记：准星线框和裂纹，加上 F3 调试层与第三人称身体。
    pub(super) fn frame_marks(
        &self,
        out: &mw_play::FrameOutput,
        cargo: Vec<mw_scene::scene::Cube>,
    ) -> Vec<mw_scene::scene::Cube> {
        use crate::debug_marks as dm;
        let mut marks = if self.command.active() {
            self.command.cubes(&self.game)
        } else {
            super::view::marks(out, &self.game)
        };
        marks.extend(cargo);
        marks.extend(self.drone_cubes());
        #[cfg(feature = "factory")]
        marks.extend(super::view::stall_cubes(&self.game.stall_marks()));
        if let Some((min, max)) = self.game.build_outline() {
            marks.extend(super::view::outline_cubes(min, max));
        }
        let player = self.game.player();
        let (feet, cfg) = (player.body.pos, &player.cfg);
        if self.command.active() || self.overlay.view != mw_player::ViewMode::First {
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

    /// B 记角（潜行时清除）、G 复制、H 粘贴、J 批量套配方。开着窗口时不认。
    pub(super) fn build_key(&mut self, key: Key) {
        use mw_play::build_tool::BuildCommand as C;
        if self.vui.ui.typing() || self.vui.ui.open() {
            return;
        }
        if self.net.is_some() {
            self.push_notice(mw_ui::i18n::tr_args(
                "desk.net.cmd_unsupported",
                &[("cmd", "blueprint")],
            ));
            return;
        }
        let command = match key {
            Key::KeyB if self.keys.contains(&Key::ShiftLeft) => C::Clear,
            Key::KeyB => C::Corner,
            Key::KeyG => C::Copy,
            Key::KeyH => C::Paste,
            _ => C::ApplyRecipe,
        };
        self.game.request_build(command);
    }

    /// 生存模式下推进开局目标。
    pub(super) fn update_goal(&mut self) {
        let ui = &self.vui.ui;
        if ui.mode() == crate::survival::Mode::Creative {
            return;
        }
        let (items, inv) = (ui.items(), &ui.player().inv);
        let has = |key: &str| items.id(key).is_some_and(|id| inv.count(id) > 0);
        #[cfg(feature = "factory")]
        let game = &mut self.game;
        #[cfg(feature = "factory")]
        let running = || game.line_running();
        #[cfg(not(feature = "factory"))]
        let running = || false;
        self.overlay.update_goal(has, running);
    }

    /// 管里在途的货和机器改过的进出面。单机读本机工厂线，联机读服务端回来的。
    #[cfg(feature = "factory")]
    pub(super) fn cargo_marks(&mut self) -> Vec<mw_scene::scene::Cube> {
        let marks: Vec<_> = self
            .game
            .pipe_cargo()
            .into_iter()
            .map(|c| mw_scene::scene::CargoMark {
                cell: c.cell,
                from: c.from,
                to: c.to,
                permille: c.permille,
                count: c.count,
                color: c.color,
            })
            .collect();
        let mut cubes = mw_scene::scene::cargo_cubes(&marks);
        cubes.extend(super::view::face_cubes(&self.game.face_marks()));
        cubes
    }

    #[cfg(not(feature = "factory"))]
    pub(super) fn cargo_marks(&mut self) -> Vec<mw_scene::scene::Cube> {
        Vec::new()
    }
}
