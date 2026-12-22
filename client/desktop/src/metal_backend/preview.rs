//! macOS 原生 Metal 后端交互预览窗口（`mw-game --backend=metal`）。

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use glam::Vec3;
use mw_metal::{FrameStats, Renderer, UpscaleMode};
use mw_scene::scene::Cube;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use super::scene::{demo_cubes, demo_frame, upload_demo_voxels};

/// 启动原生 Metal 交互预览窗口（`mw-game --backend=metal`）。
pub(super) fn run_window(time: f32) -> Result<(), String> {
    let event_loop = EventLoop::new().map_err(|e| e.to_string())?;
    let mut app = PreviewApp::new(time);
    event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
    if let Some(err) = app.error {
        return Err(err);
    }
    Ok(())
}

struct LivePreview {
    window: Arc<Window>,
    gui: egui_winit::State,
    gpu: Renderer,
    cubes: Vec<Cube>,
    eye: Vec3,
    yaw: f32,
    pitch: f32,
    keys: HashSet<KeyCode>,
    dragging: bool,
    last_cursor: Option<(f64, f64)>,
    scale: f32,
    mode: UpscaleMode,
    interp: bool,
    interp_err: Option<String>,
    last_stats: FrameStats,
    last_frame_ms: f32,
    start: Instant,
    last_tick: Instant,
}

struct PreviewApp {
    time: f32,
    live: Option<LivePreview>,
    error: Option<String>,
}

impl PreviewApp {
    fn new(time: f32) -> Self {
        Self {
            time,
            live: None,
            error: None,
        }
    }
}

impl ApplicationHandler for PreviewApp {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.live.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title(format!("mw-game {} [Metal]", crate::build_tag()))
            .with_inner_size(LogicalSize::new(1280.0, 800.0))
            .with_min_inner_size(LogicalSize::new(800.0, 500.0));
        let window = match events.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                self.error = Some(e.to_string());
                events.exit();
                return;
            }
        };
        let sz = window.inner_size();
        let mut gpu = match Renderer::window(&*window, [sz.width.max(1), sz.height.max(1)], true) {
            Ok(r) => r,
            Err(e) => {
                self.error = Some(e);
                events.exit();
                return;
            }
        };
        gpu.set_time_of_day(self.time);
        let mode = super::preferred_upscale(gpu.report());
        let scale = 0.67;
        gpu.set_upscale(scale, mode);
        upload_demo_voxels(&mut gpu);
        let ctx = egui::Context::default();
        crate::storage::fonts(&ctx);
        let gui = egui_winit::State::new(
            ctx,
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        window.request_redraw();
        let now = Instant::now();
        self.live = Some(LivePreview {
            window,
            gui,
            gpu,
            cubes: demo_cubes(),
            eye: Vec3::new(0.0, 4.0, 11.5),
            yaw: -std::f32::consts::FRAC_PI_2,
            pitch: -0.22,
            keys: HashSet::new(),
            dragging: false,
            last_cursor: None,
            scale,
            mode,
            interp: false,
            interp_err: None,
            last_stats: FrameStats::default(),
            last_frame_ms: 0.0,
            start: now,
            last_tick: now,
        });
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(live) = self.live.as_mut() else {
            return;
        };
        let resp = live.gui.on_window_event(&live.window, &event);
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(sz) if sz.width > 0 && sz.height > 0 => {
                live.gpu.resize([sz.width, sz.height]);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    if code == KeyCode::Escape && event.state == ElementState::Pressed {
                        events.exit();
                        return;
                    }
                    if event.state == ElementState::Pressed {
                        live.keys.insert(code);
                    } else {
                        live.keys.remove(&code);
                    }
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left | MouseButton::Right,
                ..
            } => {
                live.dragging = state == ElementState::Pressed && !resp.consumed;
                if !live.dragging {
                    live.last_cursor = None;
                }
            }
            WindowEvent::CursorMoved { position, .. } if live.dragging => {
                if let Some((lx, ly)) = live.last_cursor {
                    live.yaw += (position.x - lx) as f32 * 0.005;
                    live.pitch = (live.pitch - (position.y - ly) as f32 * 0.005).clamp(-1.45, 1.45);
                }
                live.last_cursor = Some((position.x, position.y));
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = live.draw_frame() {
                    self.error = Some(e);
                    events.exit();
                } else {
                    live.window.request_redraw();
                }
            }
            _ => {}
        }
    }
}

impl LivePreview {
    fn draw_frame(&mut self) -> Result<(), String> {
        let now = Instant::now();
        let dt = (now - self.last_tick).as_secs_f32().min(0.1);
        self.last_tick = now;
        let forward = Vec3::new(
            self.yaw.cos() * self.pitch.cos(),
            self.pitch.sin(),
            self.yaw.sin() * self.pitch.cos(),
        )
        .normalize();
        let right = forward.cross(Vec3::Y).normalize_or_zero();
        let speed = 7.5 * dt;
        if self.keys.contains(&KeyCode::KeyW) {
            self.eye += forward * speed;
        }
        if self.keys.contains(&KeyCode::KeyS) {
            self.eye -= forward * speed;
        }
        if self.keys.contains(&KeyCode::KeyD) {
            self.eye += right * speed;
        }
        if self.keys.contains(&KeyCode::KeyA) {
            self.eye -= right * speed;
        }
        if self.keys.contains(&KeyCode::Space) {
            self.eye.y += speed;
        }
        if self.keys.contains(&KeyCode::ShiftLeft) {
            self.eye.y -= speed;
        }

        let report = self.gpu.report().clone();
        let raw = self.gui.take_egui_input(&self.window);
        let ctx = self.gui.egui_ctx().clone();
        let (mut mode, mut scale, mut interp) = (self.mode, self.scale, self.interp);
        let (stats, frame_ms, interp_err) =
            (self.last_stats, self.last_frame_ms, self.interp_err.clone());
        let out = ctx.run_ui(raw, |ui| {
            egui::Window::new("原生 Metal / MetalFX 预览")
                .default_pos(egui::pos2(16.0, 16.0))
                .show(ui.ctx(), |ui| {
                    ui.label(format!(
                        "设备: {} ({} / {})",
                        report.device_name, report.metal_family, report.apple_gpu_family
                    ));
                    ui.horizontal(|ui| {
                        ui.label("MetalFX:");
                        ui.selectable_value(&mut mode, UpscaleMode::Off, "Off");
                        ui.selectable_value(
                            &mut mode,
                            UpscaleMode::MetalFxTemporal,
                            "MetalFX Temporal",
                        );
                        ui.selectable_value(
                            &mut mode,
                            UpscaleMode::MetalFxSpatial,
                            "MetalFX Spatial",
                        );
                    });
                    ui.add(egui::Slider::new(&mut scale, 0.50..=1.0).text("渲染比例"));
                    ui.add_enabled_ui(report.metalfx_frame_interpolation, |ui| {
                        ui.checkbox(&mut interp, "MetalFX 帧插值 (macOS 26+)");
                    });
                    if let Some(err) = &interp_err {
                        ui.colored_label(egui::Color32::LIGHT_RED, err);
                    }
                    let ms = stats.gpu_ms.unwrap_or(frame_ms);
                    ui.label(format!(
                        "分辨率: {}x{} -> {}x{} | 耗时: {:.2} ms | 超分={} 插帧={}",
                        stats.render_size[0],
                        stats.render_size[1],
                        stats.output_size[0],
                        stats.output_size[1],
                        ms,
                        stats.upscaled,
                        stats.frame_interpolated
                    ));
                    ui.separator();
                    ui.small("操作: WASD / Space / Shift 移动，鼠标拖拽视角，Esc 退出");
                    ui.small("完整玩法与光影包仍由默认 --backend=wgpu 提供；去掉 --backend=metal 重启即可回退。");
                });
        });
        self.gui
            .handle_platform_output(&self.window, out.platform_output.clone());
        if mode != self.mode || (scale - self.scale).abs() > 0.001 {
            self.mode = mode;
            self.scale = scale;
            self.gpu.set_upscale(scale, mode);
        }
        if interp != self.interp {
            match self.gpu.set_frame_interpolation(interp) {
                Ok(()) => {
                    self.interp = interp;
                    self.interp_err = None;
                }
                Err(e) => self.interp_err = Some(e),
            }
        }
        let frame = demo_frame(
            self.eye,
            forward,
            self.start.elapsed().as_secs_f32(),
            &self.cubes,
        );
        let t0 = Instant::now();
        self.last_stats = self.gpu.draw(&frame, &ctx, out, None)?;
        self.last_frame_ms = t0.elapsed().as_secs_f32() * 1000.0;
        Ok(())
    }
}
