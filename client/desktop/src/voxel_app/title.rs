//! 标题主菜单的窗口部分：把 egui 输入喂给界面层的 `Title`，画出绘制命令，
//! 并把“新建世界”“继续游戏”翻译成要开的世界。菜单本身在 `mw-ui`，不碰世界和存档。

use super::shell::{seed_from_input, Launch, Shell};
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
    notice: Option<String>,
}

impl TitleScene {
    pub fn new(shell: Shell) -> Result<Self, String> {
        Self::new_with_notice(shell, None)
    }

    pub fn new_with_notice(shell: Shell, extra: Option<String>) -> Result<Self, String> {
        let (settings, problem) = storage::load_settings();
        if let Some(p) = &problem {
            eprintln!("{p}");
        }
        let scale = crate::gameui::start_scale(settings.gui_scale);
        let worlds = storage::world_entries();
        let has_save = !worlds.is_empty();
        shell.window.set_cursor_visible(true);
        shell.window.request_redraw();
        let notice = match (extra, problem) {
            (Some(a), Some(b)) => Some(format!("{a}\n{b}")),
            (a, b) => a.or(b),
        };
        Ok(Self {
            title: Title::new((0., 0.), settings, has_save).with_worlds(worlds),
            translator: Translator::new(scale),
            points: (0., 0.),
            scale,
            start: Instant::now(),
            notice,
            shell,
        })
    }

    pub fn into_shell(self) -> Shell {
        self.shell
    }

    /// 返回要开的世界；没有选定时返回空。
    pub fn event(
        &mut self,
        events: &ActiveEventLoop,
        event: WindowEvent,
    ) -> Result<Option<Launch>, String> {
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
        if size.width == 0 || size.height == 0 {
            return Ok(None);
        }
        let ctx = self.shell.gui.egui_ctx().clone();
        let raw = self.shell.gui.take_egui_input(&self.shell.window);
        let mut launch = None;
        let mut list = DrawList::default();
        let mut scale = self.scale;
        let full = ctx.run(raw, |c| {
            let rect = c.screen_rect();
            let points = (rect.width(), rect.height());
            scale = mw_ui::effective_scale(self.title.settings().gui_scale, points);
            if points != self.points || scale != self.scale {
                (self.points, self.scale) = (points, scale);
                self.translator.set_scale(scale);
                self.title.set_size((points.0 / scale, points.1 / scale));
            }
            let (input, time) = c.input(|i| (i.events.clone(), i.time));
            let typing = self.title.is_text_editing();
            for ev in self.translator.translate(&input, time, typing) {
                for action in self.title.event(&ev) {
                    match action {
                        TitleAction::CreateWorld { seed_text, profile } => {
                            match seed_from_input(&seed_text) {
                                Some(seed) => {
                                    let profile = match profile {
                                        mw_ui::WorldProfileKind::Stable => {
                                            mw_play::WorldProfile::stable()
                                        }
                                        mw_ui::WorldProfileKind::Test => {
                                            mw_play::WorldProfile::test()
                                        }
                                    };
                                    launch = Some(Launch::Local {
                                        dir: storage::new_world_dir(),
                                        seed,
                                        profile,
                                        is_new: true,
                                    });
                                }
                                None => {
                                    self.notice =
                                        Some(mw_ui::i18n::tr("desk.title.seed_out_of_range"))
                                }
                            }
                        }
                        TitleAction::Continue => {
                            let (candidates, skipped) = storage::continue_candidates();
                            let skipped_notice = storage::format_skipped_notice(&skipped);
                            if candidates.is_empty() {
                                self.notice = Some(
                                    skipped_notice.unwrap_or_else(|| "没有可继续的存档".into()),
                                );
                            } else {
                                launch = Some(Launch::Continue {
                                    candidates,
                                    skipped_notice,
                                });
                            }
                        }
                        TitleAction::ConnectServer {
                            addr,
                            trust,
                            ticket,
                            mode,
                        } => match super::remote::parse_connect(&addr, &trust, &ticket, mode) {
                            Ok(cfg) => launch = Some(Launch::Remote(cfg)),
                            Err(err) => self.notice = Some(err),
                        },
                        TitleAction::SettingsDone(s) => {
                            if let Err(e) = storage::save_settings(&s) {
                                self.notice = Some(e);
                            }
                        }
                        TitleAction::SettingsChanged(_) => {}
                        TitleAction::Exit => events.exit(),
                        other => self.manage_world(other),
                    }
                }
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
            seconds,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[],
            fov: 0.,
            far: 0.,
        };
        self.shell.gpu.draw(&frame, &ctx, full, None)?;
        self.shell.window.request_redraw();
        Ok(None)
    }

    fn manage_world(&mut self, action: TitleAction) {
        const KEEP_BACKUPS: usize = 5;
        let res: Result<(String, Option<String>), String> = match action {
            TitleAction::RenameWorld { slug, new_name } => {
                storage::world_location(&slug).and_then(|(parent, _)| {
                    mw_save::manage::rename_world(&parent, &slug, &slug, Some(&new_name))
                        .map(|()| {
                            (
                                mw_ui::i18n::tr_args("desk.title.renamed", &[("name", &new_name)]),
                                Some(slug),
                            )
                        })
                        .map_err(|e| {
                            mw_ui::i18n::tr_args(
                                "desk.title.rename_failed",
                                &[("error", &e.to_string())],
                            )
                        })
                })
            }
            TitleAction::CopyWorld { slug } => storage::copy_world_slug(&slug).map(|dst| {
                (
                    mw_ui::i18n::tr_args("desk.title.copied", &[("name", &dst)]),
                    Some(dst),
                )
            }),
            TitleAction::BackupWorld { slug } => {
                storage::world_location(&slug).and_then(|(_, dir)| {
                    let stamp = storage::unique_backup_stamp(&dir, "b");
                    mw_save::backup::create_backup(&dir, stamp, KEEP_BACKUPS)
                        .map(|name| {
                            (
                                mw_ui::i18n::tr_args(
                                    "desk.title.backup_created",
                                    &[("name", &name)],
                                ),
                                Some(slug),
                            )
                        })
                        .map_err(|e| {
                            mw_ui::i18n::tr_args(
                                "desk.title.backup_failed",
                                &[("error", &e.to_string())],
                            )
                        })
                })
            }
            TitleAction::RestoreBackup { slug, backup } => {
                storage::world_location(&slug).and_then(|(_, dir)| {
                    let stamp = storage::unique_backup_stamp(&dir, "pre-restore");
                    mw_save::backup::restore_backup(&dir, &backup, stamp)
                        .map(|pre| {
                            (
                                mw_ui::i18n::tr_args(
                                    "desk.title.restored",
                                    &[("backup", &backup), ("snapshot", &pre)],
                                ),
                                Some(slug),
                            )
                        })
                        .map_err(|e| {
                            mw_ui::i18n::tr_args(
                                "desk.title.restore_failed",
                                &[("error", &e.to_string())],
                            )
                        })
                })
            }
            TitleAction::DeleteWorld { slug, confirm_slug } => storage::world_location(&slug)
                .and_then(|(parent, _)| {
                    mw_save::manage::delete_world(&parent, &slug, &confirm_slug)
                        .map(|()| {
                            (
                                mw_ui::i18n::tr_args("desk.title.deleted", &[("name", &slug)]),
                                None,
                            )
                        })
                        .map_err(|e| {
                            mw_ui::i18n::tr_args(
                                "desk.title.delete_failed",
                                &[("error", &e.to_string())],
                            )
                        })
                }),
            _ => return,
        };
        self.title.set_worlds(storage::world_entries());
        match res {
            Ok((msg, select)) => {
                if let Some(s) = select {
                    self.title.set_selected_world(&s);
                }
                self.title.set_status(Some(msg));
                self.notice = None;
            }
            Err(err) => {
                self.title.set_status(Some(err.clone()));
                self.notice = Some(err);
            }
        }
    }
}
