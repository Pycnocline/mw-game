//! 体素局窗口循环的输入采样、鼠标捕获和界面动作。

use super::Play;
use winit::keyboard::KeyCode as Key;

impl Play {
    /// F11：窗口与无边框全屏互换。
    pub(super) fn toggle_fullscreen(&mut self) {
        let full = self.window.fullscreen().is_some();
        self.window
            .set_fullscreen((!full).then_some(winit::window::Fullscreen::Borderless(None)));
    }

    pub(super) fn on_focus(&mut self, focused: bool) {
        self.overlay.sfx.set_focused(focused);
        self.cursor_state.note_focus(focused);
        self.sync_cursor();
        if !focused {
            self.pad.reset();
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
                    let ok = self.overlay.may_cheat(m == crate::survival::Mode::Creative);
                    self.game.set_sculpt_allowed(ok);
                    let name = mw_ui::i18n::tr(m.label_key());
                    mw_ui::i18n::tr_args("desk.flow.mode_named", &[("mode", &name)])
                },
            )
        } else {
            mw_ui::i18n::tr("desk.flow.survival_needs_cheats")
        };
        self.push_notice(text);
    }

    /// 渲染用的相机位置、朝向和上方：F5 的第三人称视角在这里换算，射线与交互不受影响。
    /// 在大环上时，上方跟着脚下的地面走。
    pub(super) fn camera_view(&self, out: &mw_play::FrameOutput) -> [glam::Vec3; 3] {
        if let Some((eye, forward)) = self.command.camera() {
            return [eye, forward, glam::Vec3::Y];
        }
        let level = (self.game.player().look.direction(), glam::Vec3::Y);
        let (forward, up) = self.game.space_view().unwrap_or(level);
        let mode = self.overlay.view;
        let (eye, forward) = self.game.render_view(mode, out.camera.eye, forward);
        [eye, forward, up]
    }

    /// 推进这一帧的爆炸和粒子。爆炸另有画面时，通用粒子就不再画它。
    pub(super) fn show_fx(&mut self, out: &mw_play::FrameOutput, dt: f32) {
        let [eye, forward, _] = self.camera_view(out);
        let settings = &self.vui.ui.ui.settings;
        self.blasts
            .update(&self.game, &out.fx_events, settings, [eye, forward], dt);
        self.particles.skip_booms = self.blasts.active();
        self.particles
            .update(&mut self.gpu, &self.game, &out.fx_events, dt);
        crate::agent::scene::record_fx_events(self.game.global_time_ms(), &out.fx_events);
    }

    /// 画面用的镜头：在 [`Self::camera_view`] 上加爆炸的震动。
    pub(super) fn shaken_view(&self, out: &mw_play::FrameOutput) -> [glam::Vec3; 3] {
        let [eye, forward, up] = self.camera_view(out);
        let settings = &self.vui.ui.ui.settings;
        [eye, self.blasts.shake(settings, forward, up), up]
    }

    /// 画面里看得见自己：第三人称或指挥台。
    pub(super) fn shows_self(&self) -> bool {
        self.command.active() || self.overlay.view != mw_player::ViewMode::First
    }

    /// 这一帧要画哪些玩家。自己在第三人称和指挥台里看得见，第一人称只留影子和倒影。
    pub(super) fn people(&self, out: &mw_play::FrameOutput, used: bool) -> crate::moving::People {
        let me = self
            .game
            .own_person(used || !matches!(out.mining, mw_player::MiningEvent::Idle));
        let mut people = crate::moving::People {
            seen: Vec::new(),
            unseen: None,
            holding: self.peers.holding().clone(),
        };
        if let Some(key) = self.game.holding() {
            people.holding.insert(0, key.to_owned());
        }
        match (out.vitals.dead, self.shows_self()) {
            (true, _) => {}
            (false, true) => people.seen.push(me),
            (false, false) => people.unseen = Some(me),
        }
        people
    }

    /// 本帧叠在画面上的标记：准星线框和裂纹，加上 F3 调试层。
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
        #[cfg(feature = "factory")]
        marks.extend(super::view::gap_cubes(self.vui.site_gaps()));
        if let Some((min, max)) = self.game.build_outline() {
            marks.extend(super::view::outline_cubes(min, max));
        }
        marks.extend(self.pinned_cubes());
        let player = self.game.player();
        let (feet, cfg) = (player.body.pos, &player.cfg);
        if self.overlay.debug && self.overlay.show_chunks {
            marks.extend(dm::chunk_borders(feet));
        }
        if self.overlay.debug && self.overlay.show_hitbox {
            let eye = player.body.eye_height;
            marks.extend(dm::hitbox(feet, cfg.radius, cfg.height, eye));
        }
        marks
    }

    /// B 记角（潜行时清除）、G 复制、H 粘贴、J 批量套配方；潜行时 G 转蓝图、H 翻面、J 列材料。
    /// 开着窗口时不认。
    pub(super) fn build_key(&mut self, key: Key) {
        use mw_play::build_tool::BuildCommand as C;
        if self.vui.ui.typing() || self.vui.ui.open() {
            return;
        }
        // 联机时能框选（封装信号芯片用），蓝图和套配方还不能。
        if self.net.is_some() && key != Key::KeyB {
            self.push_notice(mw_ui::i18n::tr_args(
                "desk.net.cmd_unsupported",
                &[("cmd", "blueprint")],
            ));
            return;
        }
        let sneak = self.keys.contains(&Key::ShiftLeft);
        let command = match key {
            Key::KeyB if sneak => C::Clear,
            Key::KeyB => C::Corner,
            Key::KeyG if sneak => C::Rotate,
            Key::KeyH if sneak => C::Mirror,
            Key::KeyJ if sneak => C::Materials,
            Key::KeyG => C::Copy,
            Key::KeyH => C::Paste,
            _ => C::ApplyRecipe,
        };
        self.game.request_build(command);
    }

    /// 生存模式下推进开局目标。
    pub(super) fn update_goal(&mut self) {
        let ui = &self.vui.ui;
        // 开着格子窗口时右侧是物品列表，小地图和坐标让开。
        self.overlay.window_open = ui.window_open();
        if ui.mode() == crate::survival::Mode::Creative {
            return;
        }
        let (items, inv) = (ui.items(), &ui.player().inv);
        let has = |key: &str| items.id(key).is_some_and(|id| inv.count(id) > 0);
        #[cfg(feature = "factory")]
        let game = &mut self.game;
        // 联机时本机没有机器状态，漏斗接走的成品到手才看得见。
        #[cfg(feature = "factory")]
        let online = self.net.is_some();
        #[cfg(feature = "factory")]
        let running = || game.line_running() || (online && has("iron_dust"));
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
        cubes.extend(crate::cart_cubes::cart_cubes(&self.game.carts()));
        cubes
    }

    #[cfg(not(feature = "factory"))]
    pub(super) fn cargo_marks(&mut self) -> Vec<mw_scene::scene::Cube> {
        Vec::new()
    }
}
