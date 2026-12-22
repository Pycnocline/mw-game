//! 标题主菜单的窗口部分：把 egui 输入喂给界面层的 `Title`，画出绘制命令，
//! 并把“新建世界”“继续游戏”“打开世界”翻译成要开的世界。菜单本身在 `mw-ui`，不碰世界和存档。

mod manage;
mod packs;
mod pad;

use super::{
    pacer::Pacer,
    shell::{seed_from_input, Launch, Shell},
};
use crate::storage;
use glam::Vec3;
use mw_scene::scene::Frame;
use mw_ui::{DrawList, Title, TitleAction};
use mw_uipaint::{paint, FlatIcons, Translator};
use std::time::Instant;
use winit::{event::WindowEvent, event_loop::ActiveEventLoop};

/// 标题背景天空一天的长度，秒。
const DAY_SECONDS: f32 = 600.;

pub struct TitleScene {
    shell: Shell,
    title: Title,
    translator: Translator,
    points: (f32, f32),
    scale: f32,
    start: Instant,
    pad: super::gamepad::GamepadInput,
    pad_last: Instant,
    notice: Option<String>,
    /// 选中的试玩场景；提示画出来一帧之后才开始搭。
    pub(super) trial: Option<&'static str>,
    input: super::binds::InputState,
    /// 正在打字：手机上要叫出软键盘。
    ime: bool,
}

impl TitleScene {
    pub fn new(shell: Shell) -> Result<Self, String> {
        Self::new_with_notice(shell, None)
    }

    pub fn new_with_notice(shell: Shell, extra: Option<String>) -> Result<Self, String> {
        let (settings, problem) = storage::load_settings();
        storage::apply_locale(&settings.locale);
        if let Some(p) = &problem {
            eprintln!("{p}");
        }
        let scale = crate::gameui::start_scale(settings.gui_scale);
        let worlds = storage::world_entries();
        shell.window.set_cursor_visible(true);
        shell.window.request_redraw();
        let notice = extra
            .into_iter()
            .chain(problem)
            .reduce(|a, b| format!("{a}\n{b}"));
        let mut title = Title::new((0., 0.), settings, !worlds.is_empty())
            .with_worlds(worlds)
            .with_available_packs(packs::AVAILABLE)
            .with_trials(super::trial::ids());
        if let Some(crash) = crate::diag::latest_new_crash() {
            title.set_crash_banner(Some(mw_ui::CrashBanner {
                file_name: crash.file_name,
                report: crash.report,
            }));
        }
        Ok(Self {
            title,
            translator: Translator::new(scale),
            points: (0., 0.),
            scale,
            start: Instant::now(),
            pad: super::gamepad::GamepadInput::new(),
            pad_last: Instant::now(),
            notice,
            trial: None,
            input: Default::default(),
            ime: false,
            shell,
        })
    }

    pub(super) fn pacer(&mut self) -> (&mut Pacer, &winit::window::Window) {
        (&mut self.shell.pacer, &self.shell.window)
    }

    pub(super) fn shell_mut(&mut self) -> &mut Shell {
        &mut self.shell
    }

    pub fn into_shell(self) -> Shell {
        if self.ime {
            self.shell.window.set_ime_allowed(false);
        }
        self.shell
    }

    /// 返回要开的世界；没有选定时返回空。
    pub fn event(
        &mut self,
        events: &ActiveEventLoop,
        event: WindowEvent,
    ) -> Result<Option<Launch>, String> {
        if self.handle_rebind_event(&event) {
            return Ok(None);
        }
        let _ = self.shell.gui.on_window_event(&self.shell.window, &event);
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                self.shell.gpu.resize(size.into());
            }
            WindowEvent::RedrawRequested => return self.draw(events),
            _ => {}
        }
        Ok(None)
    }

    fn draw(&mut self, events: &ActiveEventLoop) -> Result<Option<Launch>, String> {
        let size = self.shell.window.inner_size();
        if self.shell.pacer.hidden() || size.width == 0 || size.height == 0 {
            return Ok(None);
        }
        if let Some(id) = self.trial.take() {
            return Ok(Some(Launch::Trial(id)));
        }
        let ctx = self.shell.gui.egui_ctx().clone();
        let raw = self.shell.gui.take_egui_input(&self.shell.window);
        let mut pad_events = self.poll_pad_events();
        let mut launch = None;
        let mut list = DrawList::default();
        let mut scale = self.scale;
        let full = ctx.run_ui(raw, |root| {
            let c = root.ctx();
            let rect = c.content_rect();
            let points = (rect.width(), rect.height());
            scale = mw_ui::effective_scale(self.title.settings().gui_scale, points);
            if points != self.points || scale != self.scale {
                (self.points, self.scale) = (points, scale);
                self.translator.set_scale(scale);
                self.title.set_size((points.0 / scale, points.1 / scale));
            }
            let (input, time) = c.input(|i| (i.events.clone(), i.time));
            let typing = self.title.is_text_editing();
            for ev in self
                .translator
                .translate(&input, time, typing)
                .into_iter()
                .chain(std::mem::take(&mut pad_events))
            {
                let was_listening = self.title.listening_key();
                let actions = self.title.event(&ev);
                if was_listening
                    && !self.title.listening_key()
                    && actions
                        .iter()
                        .any(|a| matches!(a, TitleAction::SettingsChanged(_)))
                {
                    self.save_title_settings();
                }
                for action in actions {
                    match action {
                        TitleAction::CreateWorld {
                            seed_text,
                            profile,
                            packs,
                        } => match seed_from_input(&seed_text) {
                            Some(seed) => {
                                let expedition = profile == mw_ui::WorldProfileKind::Expedition;
                                let profile = match profile {
                                    mw_ui::WorldProfileKind::Stable => {
                                        mw_play::WorldProfile::stable()
                                    }
                                    mw_ui::WorldProfileKind::Test => mw_play::WorldProfile::test(),
                                    mw_ui::WorldProfileKind::Expedition => {
                                        mw_play::WorldProfile::stable()
                                    }
                                };
                                launch = Some(Launch::Local {
                                    dir: storage::new_world_dir(),
                                    seed,
                                    profile,
                                    packs: Some(packs),
                                    is_new: true,
                                    expedition,
                                });
                            }
                            None => {
                                self.notice = Some(mw_ui::i18n::tr("desk.title.seed_out_of_range"))
                            }
                        },
                        TitleAction::Continue => {
                            let (candidates, skipped) = storage::continue_candidates();
                            let skipped_notice = storage::format_skipped_notice(&skipped);
                            if candidates.is_empty() {
                                self.notice = skipped_notice
                                    .or_else(|| Some(mw_ui::i18n::tr("desk.title.no_continue")));
                            } else {
                                launch = Some(Launch::Continue {
                                    candidates,
                                    skipped_notice,
                                });
                            }
                        }
                        TitleAction::OpenWorld { slug } => launch = self.open_world(&slug),
                        TitleAction::ConnectServer {
                            addr,
                            trust,
                            ticket,
                            mode,
                        } => match super::remote::parse_connect(&addr, &trust, &ticket, mode) {
                            Ok(cfg) => launch = Some(Launch::Remote(cfg)),
                            Err(err) => self.notice = Some(err),
                        },
                        TitleAction::PerfTest => {
                            self.save_title_settings();
                            launch = Some(Launch::Perf);
                        }
                        TitleAction::SettingsDone(s) => {
                            if let Some(n) = storage::save_settings(&s).unwrap_or_else(Some) {
                                self.notice = Some(n);
                            }
                        }
                        TitleAction::SettingsChanged(s) => storage::sync_locale(&s.locale),
                        TitleAction::DismissCrashBanner { file_name } => {
                            if let Err(e) = crate::diag::acknowledge_crash(&file_name) {
                                let msg = mw_ui::i18n::tr_args(
                                    "desk.title.crash_ack_failed",
                                    &[("error", &e.to_string())],
                                );
                                crate::diag::log(mw_telemetry::Level::Warn, "title", &msg);
                                eprintln!("{msg}");
                                self.notice = Some(msg);
                            }
                        }
                        TitleAction::Exit => events.exit(),
                        other => self.manage_world(other),
                    }
                }
            }
            self.serve_keymap_request();
            let keyboard = self.title.wants_keyboard();
            // 软键盘被收起后，再点一下输入框要能重新叫出来。
            let tapped = input.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::Touch {
                        phase: egui::TouchPhase::End,
                        ..
                    }
                )
            });
            if keyboard != self.ime || keyboard && tapped {
                self.ime = keyboard;
                self.shell.window.set_ime_allowed(keyboard);
            }
            self.title.draw(&mut list);
            let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("mw-title"));
            paint(
                &c.layer_painter(layer),
                &list,
                scale,
                egui::Vec2::ZERO,
                &FlatIcons,
            );
            if let Some(n) = &self.notice {
                egui::Area::new("title-notice".into())
                    .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0., -16.))
                    .interactable(false)
                    .show(c, |ui| ui.colored_label(egui::Color32::LIGHT_RED, n));
            }
        });
        if launch.is_some() {
            self.shell.gpu.apply_egui_textures(full.textures_delta);
            return Ok(launch);
        }
        let seconds = self.start.elapsed().as_secs_f32();
        self.shell.gpu.time_of_day = 0.3 + seconds / DAY_SECONDS;
        let turn = seconds * 0.05;
        let frame = Frame {
            eye: Vec3::new(0., 12., 0.),
            forward: Vec3::new(turn.sin(), 0.08, turn.cos()),
            up: Vec3::Y,
            seconds,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 0.,
            far: 0.,
        };
        self.shell.gpu.draw(&frame, &ctx, full, None)?;
        // 标题界面前台照旧不限帧，只在失焦时降下来。
        self.shell.pacer.wait(0);
        self.shell.window.request_redraw();
        Ok(None)
    }
}
