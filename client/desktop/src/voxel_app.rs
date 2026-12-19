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
    event::{ElementState, MouseScrollDelta, WindowEvent},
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
mod remote;
pub(crate) mod shell;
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
    /// 物理左右 Ctrl 是否按下，和疾跑绑定无关（Ctrl+Q 整组丢弃用）。
    ctrl: [bool; 2],
    /// 输入法正在组字：这时的回车、方向键属于输入法，不能提交命令。
    preedit: bool,
    cursor: (f32, f32),
    left_down: bool,
    /// 玩家选了“返回标题”，窗口循环收到后换回标题界面。
    leave: bool,
    pad: gamepad::GamepadInput,
    net: Option<mw_net::NetSession>,
    last_loaded_sync: Instant,
    thread_auto: bool,
}

impl Play {
    /// 在已有的窗口上开一局：`world` 为存档目录（没有则不存档），`seed` 与 `profile` 只在新世界时起作用。
    fn open(
        shell: Shell,
        world: Option<PathBuf>,
        seed: i64,
        profile: mw_play::WorldProfile,
        high: bool,
    ) -> Result<Self, String> {
        let Shell {
            window,
            gui,
            mut gpu,
        } = shell;
        let (models, problems) = crate::voxel_pack::models();
        problems.iter().for_each(|p| eprintln!("{p}"));
        let settings = crate::storage::load_settings().0;
        let (budget, thread_mode) = pacing::resolve_budget(&settings, &profile);
        let view_cfg = pacing::view_config_for(&settings, budget.chunks);
        let radius_h = view_cfg.radius_h;
        let available = std::thread::available_parallelism().map_or(1, usize::from);
        let req_budget = thread_mode.resolve(available);
        let mut game = VoxelGame::open_profile_with_budget(
            &models,
            world.clone(),
            seed,
            view_cfg,
            profile,
            req_budget,
        )?;
        game.set_manual_autosave(true);
        let mut overlay = Overlay::new(world.clone());
        overlay.start_audio(crate::voxel_pack::pack_dir());
        overlay.load_vitals(&mut game);
        let vui = VoxelUi::in_world(&game, world.clone())?;
        for line in view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), high)? {
            eprintln!("{line}");
        }
        view::fit_fog(&mut gpu, radius_h);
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
            ctrl: [false; 2],
            preedit: false,
            cursor: (0., 0.),
            left_down: false,
            leave: false,
            pad: gamepad::GamepadInput::new(),
            net: None,
            last_loaded_sync: Instant::now(),
            thread_auto: settings.thread_auto,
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
        self.poll_remote();
        let input = self.sample(dt);
        let creative = self.vui.ui.mode() == crate::survival::Mode::Creative;
        self.overlay.sync_permissions(&mut self.game, creative);
        let began = Instant::now();
        let mut out = timed("update", || self.vui.frame(&mut self.game, &input, dt));
        self.forward_remote_edit(&out);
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
        self.finish_hud(&mut hud, &out);
        let (marks, (eye, forward)) = (self.frame_marks(&out), self.camera_view(&out));
        view::set_drops(&mut self.gpu, &self.game, &out.actors);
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
            eye,
            forward,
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
            self.ui_action(events, action);
        }
        if let Some(action) = self.overlay.take_net_action() {
            self.handle_net_action(action);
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
            WindowEvent::Ime(ime) => self.ime_event(ime),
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
}

pub use shell::run;
