//! 窗口循环：先是标题主菜单，从菜单进入一局游戏，游戏里可返回标题。

use crate::{probe::timed, voxel_ui::VoxelUi, voxel_view as view};
use glam::Vec2;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_scene::scene::Frame;
use mw_stream::{LodRing, StreamConfig};
use shell::Shell;
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::{KeyCode as Key, PhysicalKey},
    window::Window,
};

/// 一天的长度，秒。
const DAY_SECONDS: f32 = 600.;

mod flow;
mod shell;
mod title;

struct Play {
    window: Arc<Window>,
    gui: egui_winit::State,
    gpu: Renderer,
    game: VoxelGame,
    vui: VoxelUi,
    notice: (String, Instant),
    keys: HashSet<Key>,
    last: Instant,
    start: Instant,
    locked: bool,
    mouse: Vec2,
    scroll: i32,
    slot: Option<usize>,
    attack: bool,
    using: bool,
    use_pressed: bool,
    holding: String,
    /// 玩家选了“返回标题”，窗口循环收到后换回标题界面。
    leave: bool,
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
        let game = VoxelGame::open_with(&models, world.clone(), seed, far_view())?;
        let vui = VoxelUi::in_world(&game, world)?;
        for line in view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), high)? {
            eprintln!("{line}");
        }
        view::fit_fog(&mut gpu, far_view().radius_h);
        window.request_redraw();
        Ok(Self {
            window,
            gui,
            gpu,
            game,
            vui,
            notice: (String::new(), Instant::now()),
            keys: HashSet::new(),
            last: Instant::now(),
            start: Instant::now(),
            locked: false,
            mouse: Vec2::ZERO,
            scroll: 0,
            slot: None,
            attack: false,
            using: false,
            use_pressed: false,
            holding: String::new(),
            leave: false,
        })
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
        let input = self.sample();
        let mut out = timed("update", || self.vui.frame(&mut self.game, &input, dt));
        view::upload(&mut self.gpu, &mut out);
        self.holding = out.holding.clone();
        if let Some(n) = out.notices.pop() {
            self.notice = (n, now + Duration::from_secs(3));
        }
        let seconds = (now - self.start).as_secs_f32();
        self.gpu.time_of_day = 0.3 + seconds / DAY_SECONDS;
        let stats = self.game.stats();
        let mut info = format!("区块 {}  网格 {}", stats.loaded, stats.live_meshes);
        if now < self.notice.1 {
            info = format!("{}    {info}", self.notice.0);
        }
        let marks = view::marks(&out);
        let ctx = self.gui.egui_ctx().clone();
        let raw = self.gui.take_egui_input(&self.window);
        let holding = self.holding.clone();
        let full = timed("ui", || {
            self.vui.run(&mut self.game, &ctx, raw, &|c| {
                view::hud(c, &holding, &info)
            })
        });
        let frame = Frame {
            eye: out.camera.eye,
            forward: self.game.player().look.direction(),
            seconds,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &marks,
        };
        timed("render", || self.gpu.draw(&frame, &ctx, full, None))?;
        crate::probe::gauges(stats.loaded, stats.live_meshes, self.gpu.gpu_ms());
        for action in self.vui.take_actions() {
            self.vui.vault_action(&mut self.game, &action);
            self.ui_action(events, action);
        }
        self.window.request_redraw();
        Ok(())
    }

    fn event(&mut self, events: &ActiveEventLoop, event: WindowEvent) -> Result<(), String> {
        let _ = self.gui.on_window_event(&self.window, &event);
        match event {
            WindowEvent::CloseRequested => {
                self.save();
                events.exit()
            }
            WindowEvent::Focused(false) => self.grab(false),
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                self.gpu.resize(size.into());
            }
            WindowEvent::RedrawRequested => self.draw(events)?,
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(k) = event.physical_key {
                    if event.state.is_pressed() && !event.repeat {
                        self.key_down(k);
                    } else if !event.state.is_pressed() {
                        self.keys.remove(&k);
                    }
                }
            }
            WindowEvent::MouseInput { button, state, .. } => {
                let down = state == ElementState::Pressed;
                if self.vui.ui.open() {
                    // 界面接管鼠标，点击交给界面。
                } else if down && !self.locked {
                    self.grab(true);
                } else if button == MouseButton::Left {
                    self.attack = down;
                } else if button == MouseButton::Right {
                    self.using = down;
                    self.use_pressed |= down;
                }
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

/// 流式加载范围：近处细网格，远处按距离合并成粗网格，视距比细网格单独能撑的更远。
fn far_view() -> StreamConfig {
    StreamConfig {
        radius_h: 14,
        lod: vec![LodRing { from: 7, step: 2 }, LodRing { from: 10, step: 4 }],
        ..StreamConfig::default()
    }
}

/// 种子：环境变量 `MW_SEED`，否则固定值，方便复现。
pub use shell::run;
