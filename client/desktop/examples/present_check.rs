//! 开一个小窗口插帧送画面，确认从别的线程呈现在这台机器上走得通：能送、能改大小、能撤掉再装上。
//! 走不通时以失败退出。游戏里真实帧不足 50 时不插帧，这里不管帧率一律插：没有显卡的机器只有十来帧。
//! `--full` 不限帧，看显卡占满时推算的画面送不送得出去。
//! cargo run --release --locked -p mw-desktop --example present_check
#![deny(missing_docs, unsafe_code)]

use glam::Vec3;
use mw_graphics::framegen::{Extrapolator, Presented};
use mw_graphics::{Quality, Renderer, UpscaleMethod};
use mw_scene::scene::{Cube, Frame};
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

/// 每一轮送出这么多张推算的画面才算走通。
const ENOUGH: u64 = 60;
/// 一轮最多等这么久。
const LIMIT: Duration = Duration::from_secs(60);
/// 每一轮的窗口大小：装上、改大小、撤掉重装各一轮。
const ROUNDS: [[u32; 2]; 3] = [[256, 144], [320, 180], [256, 144]];

/// 真实帧限到每秒约 60，给没有显卡的机器留出推算的余量。
const GAP: Duration = Duration::from_micros(16_600);

struct Check {
    window: Arc<Window>,
    gpu: Renderer,
    frames: u32,
    round: usize,
    since: Instant,
    /// 下一帧最早什么时候画。
    due: Instant,
    /// 这一轮开始时已经送出的数量。
    before: Presented,
}

impl Check {
    fn new(events: &ActiveEventLoop) -> Result<Self, String> {
        let [w, h] = ROUNDS[0];
        let attrs = Window::default_attributes()
            .with_title("呈现检查")
            .with_inner_size(PhysicalSize::new(w, h));
        let window = Arc::new(events.create_window(attrs).map_err(|e| e.to_string())?);
        let size = window.inner_size().into();
        let mut gpu = Renderer::window(window.clone(), size, false, UpscaleMethod::Own)?;
        gpu.set_quality(Quality {
            temporal: true,
            method: UpscaleMethod::Own,
            ..Quality::default()
        });
        install(&mut gpu)?;
        window.request_redraw();
        Ok(Self {
            window,
            gpu,
            frames: 0,
            round: 0,
            since: Instant::now(),
            due: Instant::now(),
            before: Presented::default(),
        })
    }

    /// 画一帧。全部走通时返回 `true`。
    fn draw(&mut self) -> Result<bool, String> {
        let full = std::env::args().any(|a| a == "--full");
        let rest = self.due.checked_duration_since(Instant::now());
        if let Some(rest) = rest.filter(|_| !full) {
            std::thread::sleep(rest);
        }
        self.due = (self.due + GAP).max(Instant::now());
        self.frames += 1;
        let t = self.frames as f32;
        let ground = [Cube {
            center: [0., -1., 20.],
            size: [80., 1., 80.],
            color: 0x6fae52,
            glow: 0.,
        }];
        let frame = Frame {
            eye: Vec3::new(0.02 * t, 4., -4.).into(),
            forward: Vec3::new(0., -0.15, 1.).normalize(),
            up: Vec3::Y,
            seconds: t / 60.,
            landscape: &[],
            structures: &ground,
            revision: 1,
            moving: &[],
            fov: 0.,
            far: 0.,
        };
        let ctx = egui::Context::default();
        let out = ctx.run_ui(Default::default(), |_| {});
        self.gpu.draw(&frame, &ctx, out, None)?;
        if let Some(why) = self.gpu.frame_generation_problem() {
            return Err(format!("插帧停了：{why}"));
        }
        let count = self.gpu.presented().ok_or("呈现线程没有接手窗口")?;
        let made = count.generated - self.before.generated;
        let real = count.real - self.before.real;
        if made < ENOUGH {
            if self.since.elapsed() > LIMIT {
                return Err(format!(
                    "第 {} 轮只推算了 {made} 帧，真实 {real} 帧",
                    self.round + 1
                ));
            }
            return Ok(false);
        }
        println!(
            "第 {} 轮：真实 {real} 帧，推算 {made} 帧，{:.1} 秒",
            self.round + 1,
            self.since.elapsed().as_secs_f32()
        );
        self.next(count)
    }

    fn next(&mut self, count: Presented) -> Result<bool, String> {
        self.round += 1;
        let Some(&[w, h]) = ROUNDS.get(self.round) else {
            return Ok(true);
        };
        self.before = count;
        if self.round == 2 {
            // 撤掉再装上，窗口画面要还得回来、借得出去。
            self.gpu.remove_frame_generator();
            install(&mut self.gpu)?;
            self.before = Presented::default();
        }
        let _ = self.window.request_inner_size(PhysicalSize::new(w, h));
        self.gpu.resize([w, h]);
        self.since = Instant::now();
        Ok(false)
    }
}

fn install(gpu: &mut Renderer) -> Result<(), String> {
    gpu.set_frame_generator(|device| Box::new(Extrapolator::new(device)))?;
    gpu.set_generation_mode(mw_graphics::framegen::Mode::Always);
    Ok(())
}

#[derive(Default)]
struct App {
    check: Option<Check>,
    result: Option<Result<(), String>>,
}

impl App {
    fn finish(&mut self, events: &ActiveEventLoop, result: Result<(), String>) {
        self.result = Some(result);
        // 先停下呈现线程再关窗口。
        self.check = None;
        events.exit();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.check.is_none() && self.result.is_none() {
            match Check::new(events) {
                Ok(check) => self.check = Some(check),
                Err(e) => self.finish(events, Err(e)),
            }
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(check) = &mut self.check else { return };
        match event {
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                check.gpu.resize(size.into());
            }
            WindowEvent::CloseRequested => self.finish(events, Err("窗口被关掉".into())),
            WindowEvent::RedrawRequested => match check.draw() {
                Ok(false) => check.window.request_redraw(),
                Ok(true) => self.finish(events, Ok(())),
                Err(e) => self.finish(events, Err(e)),
            },
            _ => {}
        }
    }
}

fn main() -> Result<(), String> {
    let mut app = App::default();
    let events = EventLoop::new().map_err(|e| e.to_string())?;
    events.run_app(&mut app).map_err(|e| e.to_string())?;
    app.result.unwrap_or_else(|| Err("没有开始".into()))
}
