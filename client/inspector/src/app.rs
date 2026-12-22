//! 窗口与离屏出图。画面由客户端渲染库负责，这里不直接碰图形接口。

use crate::state::State;
use crate::{font, source, ui};
use mw_graphics::{Renderer, UpscaleMethod};
use mw_scene::scene::Frame;
use std::path::Path;
use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

const SIZE: [u32; 2] = [1440, 900];

/// 界面盖满画面，场景留空。
fn empty() -> Frame<'static> {
    Frame {
        eye: Default::default(),
        forward: glam::Vec3::NEG_Z,
        up: glam::Vec3::Y,
        seconds: 0.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 0.,
        far: 0.,
    }
}

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    ctx.set_theme(egui::Theme::Dark);
    font::install(&ctx);
    ctx
}

pub fn shot(mut state: State, path: &Path) -> Result<(), String> {
    let mut size = SIZE;
    if state.tab == crate::state::Tab::Values {
        size[1] = 1300;
    }
    let mut gpu = Renderer::offscreen(size, false)?;
    let ctx = context();
    // 第一遍量尺寸，第二遍才是最终布局；字形贴图两遍都要交给渲染器。
    for file in [None, Some(path)] {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(size[0] as f32, size[1] as f32),
            )),
            ..Default::default()
        };
        let full = ctx.run_ui(raw, |root| ui::show(root, &mut state));
        gpu.draw(&empty(), &ctx, full, file)?;
    }
    gpu.wait_idle()?;
    for (path, result) in gpu.take_shots() {
        result.map_err(|e| format!("存不了 {}：{e}", path.display()))?;
    }
    Ok(())
}

struct Open {
    window: Arc<Window>,
    gui: egui_winit::State,
    gpu: Renderer,
}

impl Open {
    fn new(events: &ActiveEventLoop) -> Result<Self, String> {
        let attrs = Window::default_attributes()
            .with_title("引擎调试器")
            .with_inner_size(LogicalSize::new(SIZE[0], SIZE[1]));
        let window = Arc::new(events.create_window(attrs).map_err(|e| e.to_string())?);
        let size = window.inner_size().into();
        let gpu = Renderer::window(window.clone(), size, false, UpscaleMethod::General)?;
        let gui = egui_winit::State::new(
            context(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );
        window.request_redraw();
        Ok(Self { window, gui, gpu })
    }

    fn draw(&mut self, state: &mut State) -> Result<(), String> {
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        let raw = self.gui.take_egui_input(&self.window);
        let ctx = self.gui.egui_ctx().clone();
        let full = ctx.run_ui(raw, |root| ui::show(root, state));
        let out = full.platform_output.clone();
        self.gui.handle_platform_output(&self.window, out);
        self.gpu.draw(&empty(), &ctx, full, None)?;
        if ctx.has_requested_repaint() {
            self.window.request_redraw();
        }
        Ok(())
    }

    fn event(
        &mut self,
        events: &ActiveEventLoop,
        event: WindowEvent,
        state: &mut State,
    ) -> Result<(), String> {
        // 没有输入就不重画，开着不占资源。
        if self.gui.on_window_event(&self.window, &event).repaint {
            self.window.request_redraw();
        }
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                self.gpu.resize(size.into());
                self.window.request_redraw();
            }
            WindowEvent::RedrawRequested => return self.draw(state),
            _ => {}
        }
        Ok(())
    }
}

struct App {
    state: State,
    open: Option<Open>,
    error: Option<String>,
}

impl App {
    fn check<T>(&mut self, events: &ActiveEventLoop, result: Result<T, String>) -> Option<T> {
        result
            .map_err(|e| {
                self.error = Some(e);
                events.exit();
            })
            .ok()
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.open.is_none() {
            self.open = self.check(events, Open::new(events));
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let Some(open) = &mut self.open {
            let result = open.event(events, event, &mut self.state);
            self.check(events, result);
        }
    }
}

pub fn window(mut state: State) -> Result<(), String> {
    state.files = source::recent();
    let events = EventLoop::new().map_err(|e| e.to_string())?;
    let mut app = App {
        state,
        open: None,
        error: None,
    };
    events.run_app(&mut app).map_err(|e| e.to_string())?;
    app.error.map_or(Ok(()), Err)
}
