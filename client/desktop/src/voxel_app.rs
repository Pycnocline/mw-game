//! 窗口循环：先是标题主菜单，从菜单进入一局游戏，游戏里可返回标题。

use crate::{overlay::Overlay, probe::timed, voxel_ui::VoxelUi, voxel_view as view};
use glam::Vec2;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_scene::scene::Frame;
use shell::Shell;
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    event::{ElementState, Ime, MouseScrollDelta, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::KeyCode as Key,
    window::Window,
};

mod binds;
mod flow;
mod gamepad;
mod input;
mod life;
mod lookat;
mod pacing;
mod pick;
mod shell;
mod shot;
mod status;
mod title;

struct Play {
    window: Arc<Window>,
    gui: egui_winit::State,
    gpu: Renderer,
    world: Option<PathBuf>,
    game: VoxelGame,
    vui: VoxelUi,
    notice: (String, Instant),
    keys: HashSet<Key>,
    last: Instant,
    /// 帧率上限用：下一帧最早开始的时刻。
    next_frame: Instant,
    /// 主线程每帧工作耗时（毫秒，平滑）。
    frame_ms: f32,
    fps: f32,
    present: String,
    start: Instant,
    locked: bool,
    mouse: Vec2,
    scroll: i32,
    slot: Option<usize>,
    attack: bool,
    /// 下一帧截图。
    shot: bool,
    /// 中键：下一帧选取准星对着的东西。
    pick: bool,
    using: bool,
    use_pressed: bool,
    holding: String,
    overlay: Overlay,
    /// 叠加界面（聊天、地图）正占着鼠标。
    free: bool,
    ime: bool,
    sprint_tap: bool,
    cursor: (f32, f32),
    left_down: bool,
    /// 玩家选了“返回标题”，窗口循环收到后换回标题界面。
    leave: bool,
    pad: gamepad::GamepadInput,
}

impl Play {
    /// 在已有的窗口上开一局：`world` 为存档目录（没有则不存档），`seed` 只在新世界时起作用。
    fn open(shell: Shell, world: Option<PathBuf>, seed: i64, high: bool) -> Result<Self, String> {
        let Shell {
            window,
            gui,
            mut gpu,
        } = shell;
        let (models, problems) = crate::voxel_pack::models();
        problems.iter().for_each(|p| eprintln!("{p}"));
        let mut game = VoxelGame::open_with(&models, world.clone(), seed, pacing::view_config())?;
        let mut overlay = Overlay::new(world.clone());
        overlay.start_audio(crate::voxel_pack::pack_dir());
        overlay.load_vitals(&mut game);
        let vui = VoxelUi::in_world(&game, world.clone())?;
        for line in view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), high)? {
            eprintln!("{line}");
        }
        view::fit_fog(&mut gpu, pacing::view_config().radius_h);
        window.request_redraw();
        let mut play = Self {
            window,
            gui,
            gpu,
            world,
            game,
            vui,
            notice: (String::new(), Instant::now()),
            keys: HashSet::new(),
            last: Instant::now(),
            next_frame: Instant::now(),
            frame_ms: 0.,
            fps: 0.,
            present: String::new(),
            start: Instant::now(),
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
            cursor: (0., 0.),
            left_down: false,
            leave: false,
            pad: gamepad::GamepadInput::new(),
        };
        play.apply_settings();
        Ok(play)
    }

    fn into_shell(self) -> Shell {
        Shell {
            window: self.window,
            gui: self.gui,
            gpu: self.gpu,
        }
    }

    fn draw(&mut self, events: &ActiveEventLoop) -> Result<(), String> {
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        crate::probe::frame();
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.1);
        self.last = now;
        self.note_frame(dt);
        let input = self.sample(dt);
        let creative = self.vui.ui.mode() == crate::survival::Mode::Creative;
        self.game.allow_flight(self.overlay.may_cheat(creative));
        let began = Instant::now();
        let mut out = timed("update", || self.vui.frame(&mut self.game, &input, dt));
        crate::probe::step_times(self.game.step_times(), began.elapsed());
        self.do_pick(&out);
        view::upload(&mut self.gpu, &mut out);
        self.on_life(&out, dt);
        self.holding = out.holding.clone();
        if let Some(n) = out.notices.pop() {
            self.notice = (n, now + Duration::from_secs(3));
        }
        let seconds = (now - self.start).as_secs_f32();
        self.overlay
            .update(&self.game, dt, seconds as f64, self.vui.ui.paused());
        self.gpu.time_of_day = self.overlay.clock.fraction();
        view::set_environment(&mut self.gpu, &out.environment);
        let stats = self.game.stats();
        self.sync_overlay();
        let notice = (now < self.notice.1).then(|| self.notice.0.clone());
        self.update_look(&out, input.movement.sneak);
        let perf = (self.present.as_str(), self.frame_ms, self.gpu.gpu_ms());
        let mut hud = status::hud_info(&self.game, &self.vui.ui, notice.as_deref(), perf);
        self.show_fps(&mut hud);
        let marks = view::marks(&out);
        view::set_drops(&mut self.gpu, &self.game);
        let ctx = self.gui.egui_ctx().clone();
        let mut raw = self.gui.take_egui_input(&self.window);
        if self.overlay.take_swallow() {
            raw.events.retain(|e| {
                !matches!(
                    e,
                    egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Ime(_)
                )
            });
        }
        let overlay = &self.overlay;
        let full = timed("ui", || {
            self.vui
                .run(&mut self.game, &ctx, raw, &|c| overlay.draw(c, &hud))
        });
        let frame = Frame {
            eye: out.camera.eye,
            forward: self.game.player().look.direction(),
            seconds,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &marks,
            fov: self.fov(out.camera.fov_scale),
            far: self.far(),
        };
        let shot = self.shot_path();
        let drawn = timed("render", || {
            self.gpu.draw(&frame, &ctx, full, shot.as_deref())
        });
        self.report_shots();
        drawn?;
        crate::probe::gauges(stats.loaded, stats.live_meshes, self.gpu.gpu_ms());
        crate::probe::draw_times(self.gpu.draw_times());
        for action in self.vui.take_actions() {
            self.vui.vault_action(&mut self.game, &action);
            self.ui_action(events, action);
        }
        let work = now.elapsed().as_secs_f32() * 1000.;
        self.frame_ms += (work - self.frame_ms) * 0.05;
        timed("pace", || self.limit_rate());
        self.window.request_redraw();
        Ok(())
    }

    fn event(&mut self, events: &ActiveEventLoop, event: WindowEvent) -> Result<(), String> {
        let _ = self.gui.on_window_event(&self.window, &event);
        match event {
            WindowEvent::CloseRequested => {
                self.save_on_exit();
                events.exit()
            }
            WindowEvent::Focused(focused) => self.on_focus(focused),
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                self.gpu.resize(size.into());
            }
            WindowEvent::RedrawRequested => self.draw(events)?,
            WindowEvent::KeyboardInput { event, .. } => self.keyboard(event),
            WindowEvent::Ime(Ime::Commit(text)) => self.overlay.commit(&text),
            WindowEvent::CursorMoved { position, .. } => self.cursor_moved(position),
            WindowEvent::MouseInput { button, state, .. } => {
                self.mouse_button(button, state == ElementState::Pressed)
            }
            WindowEvent::MouseWheel { delta, .. } if self.overlay.map.open => {
                let y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(v) => v.y as f32,
                };
                self.overlay.map.zoom(y.signum() as i32);
            }
            WindowEvent::MouseWheel { delta, .. } if self.locked => {
                let y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(v) => v.y as f32,
                };
                self.scroll -= y.signum() as i32;
            }
            _ => {}
        }
        Ok(())
    }

    fn key_down(&mut self, key: Key) {
        const DIGITS: [Key; 9] = [
            Key::Digit1,
            Key::Digit2,
            Key::Digit3,
            Key::Digit4,
            Key::Digit5,
            Key::Digit6,
            Key::Digit7,
            Key::Digit8,
            Key::Digit9,
        ];
        match key {
            // Esc 交给界面：打开暂停菜单或关闭当前界面。
            Key::Escape => {}
            Key::ControlLeft => {
                self.sprint_tap = true;
                self.keys.insert(key);
            }
            Key::KeyQ => self.throw_key(),
            Key::F2 => self.shot = true,
            Key::F7 => self.toggle_look_panel(),
            Key::KeyC => match self.vui.ui.toggle_mode() {
                Ok(mode) => {
                    self.notice = (
                        format!("{}模式", mode.label()),
                        Instant::now() + Duration::from_secs(3),
                    )
                }
                Err(e) => self.notice = (e, Instant::now() + Duration::from_secs(3)),
            },
            k => {
                self.keys.insert(k);
                self.slot = DIGITS.iter().position(|d| *d == k).or(self.slot);
            }
        }
    }
}

pub use shell::run;
