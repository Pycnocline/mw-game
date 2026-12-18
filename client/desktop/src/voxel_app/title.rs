//! 标题主菜单的窗口部分：把 egui 输入喂给界面层的 `Title`，画出绘制命令，
//! 并把“新建世界”“继续游戏”翻译成要开的世界。菜单本身在 `mw-ui`，不碰世界和存档。

use super::shell::{fresh_seed, Launch, Shell};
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
        let (settings, problem) = storage::load_settings();
        if let Some(p) = &problem {
            eprintln!("{p}");
        }
        let scale = settings.gui_scale;
        let has_save = !storage::saved_worlds().is_empty();
        shell.window.set_cursor_visible(true);
        shell.window.request_redraw();
        Ok(Self {
            title: Title::new((0., 0.), settings, has_save),
            translator: Translator::new(scale),
            points: (0., 0.),
            scale,
            start: Instant::now(),
            notice: problem,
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
            scale = self
                .title
                .settings()
                .gui_scale
                .min(points.1 / 420.)
                .max(0.5);
            if points != self.points || scale != self.scale {
                (self.points, self.scale) = (points, scale);
                self.translator.set_scale(scale);
                self.title.set_size((points.0 / scale, points.1 / scale));
            }
            let (input, time) = c.input(|i| (i.events.clone(), i.time));
            for ev in self.translator.translate(&input, time, false) {
                for action in self.title.event(&ev) {
                    match action {
                        TitleAction::NewWorld => {
                            launch = Some(Launch {
                                dir: storage::new_world_dir(),
                                seed: fresh_seed(),
                            })
                        }
                        TitleAction::Continue => {
                            launch = storage::saved_worlds().into_iter().next().map(|w| Launch {
                                dir: Some(w.dir),
                                seed: fresh_seed(),
                            })
                        }
                        TitleAction::SettingsDone(s) => {
                            if let Err(e) = storage::save_settings(&s) {
                                self.notice = Some(e);
                            }
                        }
                        TitleAction::SettingsChanged(_) => {}
                        TitleAction::Exit => events.exit(),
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
}
