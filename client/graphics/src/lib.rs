//! GPU ownership ends here. Render inputs borrow a complete, read-only scene.
mod capture;
mod device;
mod draw_times;
mod geometry;
mod gpu_timer;
mod pipeline;
pub mod voxel;

pub use device::GpuReport;
use device::Screen;
pub use draw_times::DrawTimes;
use geometry::{cube_mesh, Batch, Camera};
use mw_scene::scene::Frame;
use mw_scene::voxel::sky::DayCycle;
use pipeline::{depth_attachment, Passes};
use std::path::Path;
use std::time::Instant;
use wgpu::*;

pub struct Renderer {
    times: DrawTimes,
    screen: Screen,
    pipelines: Passes,
    mesh: Buffer,
    revision: Option<u64>,
    landscape: Batch,
    casters: Batch,
    structures: Batch,
    moving: Batch,
    hud: egui_wgpu::Renderer,
    voxel: Option<voxel::VoxelRenderer>,
    shots: capture::Shots,
    /// Time of day, 0 = midnight, 0.5 = noon. Drives sky, fog and skylight.
    pub time_of_day: f32,
}

impl Renderer {
    pub fn window(
        target: impl Into<SurfaceTarget<'static>>,
        size: [u32; 2],
        compat: bool,
    ) -> Result<Self, String> {
        Self::new(Screen::open(Some(target.into()), size, compat)?)
    }

    /// Screenshots finished or failed since the last call; never waits. Call once a frame.
    pub fn take_shots(&mut self) -> Vec<(std::path::PathBuf, Result<(), String>)> {
        self.shots.poll(&self.screen.device)
    }

    pub fn offscreen(size: [u32; 2], compat: bool) -> Result<Self, String> {
        Self::new(Screen::open(None, size, compat)?)
    }

    fn new(screen: Screen) -> Result<Self, String> {
        let device = &screen.device;
        device.push_error_scope(ErrorFilter::Validation);
        let pipelines = Passes::new(device, screen.format, screen.samples);
        let mesh = cube_mesh(device);
        let hud = egui_wgpu::Renderer::new(device, screen.format, None, 1, true);
        if let Some(err) = pollster::block_on(device.pop_error_scope()) {
            return Err(err.to_string());
        }
        Ok(Self {
            times: DrawTimes::default(),
            screen,
            pipelines,
            mesh,
            hud,
            voxel: None,
            shots: Default::default(),
            time_of_day: 0.45,
            revision: None,
            landscape: Batch::default(),
            casters: Batch::default(),
            structures: Batch::default(),
            moving: Batch::default(),
        })
    }

    /// Turns on the chunk renderer. `pack` selects the shader set; unusable
    /// packs fall back to the built-in baseline. Returns the pack in use.
    pub fn enable_voxels(
        &mut self,
        tiles: &voxel::textures::TileSet,
        pack: &voxel::pack::ShaderPack,
    ) -> Result<String, String> {
        let s = &self.screen;
        let v = voxel::VoxelRenderer::new(&s.device, &s.queue, s.format, s.samples, tiles, pack)?;
        let origin = v.pack_origin.clone();
        self.voxel = Some(v);
        Ok(origin)
    }

    /// Chunk renderer, once enabled. Use it to feed meshes.
    pub fn voxels(&mut self) -> Option<(&mut voxel::VoxelRenderer, &wgpu::Device)> {
        let device = &self.screen.device;
        self.voxel.as_mut().map(|v| (v, device))
    }

    /// 最近一帧 `draw` 各阶段的 CPU 耗时。
    pub fn draw_times(&self) -> DrawTimes {
        self.times
    }

    /// 最近一帧的 GPU 耗时（毫秒）。设备不支持时间戳查询时为 `None`。
    pub fn gpu_ms(&self) -> Option<f32> {
        self.screen.timer.as_ref()?.last_ms
    }

    /// 当前显卡、驱动与后端的详细参数。
    pub fn gpu_report(&self) -> &GpuReport {
        &self.screen.gpu
    }

    /// 垂直同步开关；关闭时用显卡支持的最快非同步模式。返回当前模式名。
    pub fn set_vsync(&mut self, on: bool) -> String {
        format!("{:?}", self.screen.set_vsync(on))
    }

    /// 当前呈现模式名；离屏渲染没有。
    pub fn present_mode(&self) -> Option<String> {
        self.screen.present_mode().map(|m| format!("{m:?}"))
    }

    pub fn resize(&mut self, size: [u32; 2]) {
        self.screen.resize(size);
    }

    fn scene(&mut self, encoder: &mut CommandEncoder, frame: &Frame<'_>, target: &TextureView) {
        let s = &self.screen;
        let p = &self.pipelines;
        let camera = Camera::new(frame, s.size, s.format.is_srgb());
        s.queue
            .write_buffer(&p.camera, 0, bytemuck::bytes_of(&camera));
        if self.revision.is_none() {
            self.landscape.upload(&s.device, &s.queue, frame.landscape);
            let casters: Vec<_> = frame
                .landscape
                .iter()
                .copied()
                .filter(|c| c.glow >= 0. && c.center[1] < 14.)
                .collect();
            self.casters.upload(&s.device, &s.queue, &casters);
        }
        if self.revision != Some(frame.revision) {
            self.structures
                .upload(&s.device, &s.queue, frame.structures);
            self.revision = Some(frame.revision);
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("sunlight"),
                color_attachments: &[],
                depth_stencil_attachment: depth_attachment(&p.shadow, StoreOp::Store),
                ..Default::default()
            });
            pass.set_pipeline(&p.depth);
            pass.set_bind_group(0, &p.global, &[]);
            pass.set_vertex_buffer(0, self.mesh.slice(..));
            self.casters.draw(&mut pass);
            self.structures.draw(&mut pass);
        }
        self.moving.upload(&s.device, &s.queue, frame.moving);
        let sky = DayCycle::new(self.time_of_day).state();
        let active_voxels = self.voxel.as_mut().filter(|v| v.has_chunks()).map(|v| {
            let vp = Camera::view_proj(frame, s.size);
            v.prepare(&s.queue, vp, frame.eye, frame.seconds, &sky);
            v.draw_shadow(encoder);
            &*v
        });
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("coast"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: s.color.as_ref().unwrap_or(target),
                resolve_target: s.color.as_ref().map(|_| target),
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: if s.color.is_some() {
                        StoreOp::Discard
                    } else {
                        StoreOp::Store
                    },
                },
            })],
            depth_stencil_attachment: depth_attachment(&s.depth, StoreOp::Discard),
            ..Default::default()
        });
        match active_voxels.as_ref() {
            Some(v) => v.draw_sky(&mut pass),
            None => {
                pass.set_pipeline(&p.sky);
                pass.set_bind_group(0, &p.global, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        pass.set_pipeline(&p.terrain);
        pass.set_bind_group(0, &p.global, &[]);
        pass.set_bind_group(1, &p.sampling, &[]);
        pass.set_vertex_buffer(0, self.mesh.slice(..));
        self.structures.draw(&mut pass);
        self.moving.draw(&mut pass);
        if active_voxels.is_none() {
            self.landscape.draw(&mut pass);
        }
        if let Some(v) = active_voxels {
            v.draw(&mut pass);
        }
    }

    pub fn draw(
        &mut self,
        frame: &Frame<'_>,
        ctx: &egui::Context,
        out: egui::FullOutput,
        file: Option<&Path>,
    ) -> Result<(), String> {
        let s = &self.screen;
        for (id, delta) in &out.textures_delta.set {
            self.hud.update_texture(&s.device, &s.queue, *id, delta);
        }
        let t0 = Instant::now();
        let present = s.acquire()?;
        let acquired = t0.elapsed();
        // Window frames are copied out once drawn; offscreen tools draw into their own texture.
        let snapshot = file
            .filter(|_| present.is_none())
            .map(|_| capture::texture(&s.device, s.size, s.format));
        let copy_out = self
            .shots
            .window_copy(file, present.is_some(), s.can_copy_surface());
        if let Some(texture) = snapshot
            .as_ref()
            .or_else(|| present.as_ref().map(|p| &p.texture))
        {
            let target = texture.create_view(&Default::default());
            let mut encoder = s.device.create_command_encoder(&Default::default());
            if let Some(t) = &s.timer {
                t.begin(&mut encoder);
            }
            let t1 = Instant::now();
            self.scene(&mut encoder, frame, &target);
            let scene = t1.elapsed();
            let t2 = Instant::now();
            let s = &self.screen;
            let screen = egui_wgpu::ScreenDescriptor {
                size_in_pixels: s.size,
                pixels_per_point: out.pixels_per_point,
            };
            let paint = ctx.tessellate(out.shapes, out.pixels_per_point);
            let extra = self
                .hud
                .update_buffers(&s.device, &s.queue, &mut encoder, &paint, &screen);
            {
                let pass = encoder.begin_render_pass(&RenderPassDescriptor {
                    label: Some("hud"),
                    color_attachments: &[Some(RenderPassColorAttachment {
                        view: &target,
                        resolve_target: None,
                        ops: Operations {
                            load: LoadOp::Load,
                            store: StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
                self.hud
                    .render(&mut pass.forget_lifetime(), &paint, &screen);
            }
            let hud = t2.elapsed();
            let window = present.as_ref().filter(|_| copy_out).map(|p| &p.texture);
            let readback =
                capture::Shots::record(&s.device, &mut encoder, snapshot.as_ref(), window);
            let wrote = self.screen.timer.as_ref().is_some_and(|t| t.will_write());
            if let Some(t) = &mut self.screen.timer {
                t.end(&mut encoder);
            }
            let s = &self.screen;
            let t3 = Instant::now();
            s.queue.submit(extra.into_iter().chain([encoder.finish()]));
            let submit = t3.elapsed();
            if let Some(t) = &mut self.screen.timer {
                t.collect(&self.screen.device, wrote);
            }
            let s = &self.screen;
            let t4 = Instant::now();
            if let Some(p) = present {
                p.present();
            }
            self.times = DrawTimes::of([acquired, scene, hud, submit, t4.elapsed()]);
            if let (Some(readback), Some(path)) = (readback, file) {
                let offscreen = snapshot.is_some();
                self.shots.submitted(&s.device, readback, path, offscreen)?;
            }
        }
        for id in out.textures_delta.free {
            self.hud.free_texture(&id);
        }
        Ok(())
    }
}
