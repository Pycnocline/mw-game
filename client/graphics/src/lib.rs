//! GPU ownership ends here. Render inputs borrow a complete, read-only scene.
mod blit;
mod capture;
mod device;
mod device_select;
mod diagnostics;
mod draw_times;
mod geometry;
mod gpu_timer;
mod hud_sync;
mod motion;
mod pipeline;
pub mod players;
mod scene;
mod stage;
mod targets;
mod upscale;
mod view;
pub mod voxel;

pub use device::GpuReport;
use device::Screen;
pub use draw_times::DrawTimes;
use geometry::{cube_mesh, Batch};
pub use gpu_timer::GpuParts;
use mw_scene::scene::Frame;
use pipeline::Passes;
pub use stage::Quality;
use std::path::Path;
use std::time::Instant;
pub use voxel::VoxelStats;
use wgpu::*;

pub struct Renderer {
    times: DrawTimes,
    screen: Screen,
    pipelines: Passes,
    stage: stage::Stage,
    mesh: Buffer,
    revision: Option<u64>,
    landscape: Batch,
    casters: Batch,
    structures: Batch,
    moving: Batch,
    avatars: Vec<(mw_scene::scene::Cube, glam::Quat)>,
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
        let validation = device.push_error_scope(ErrorFilter::Validation);
        let pipelines = Passes::new(device);
        let stage = stage::Stage::new(device, screen.size, screen.output(), &pipelines.layouts);
        let mesh = cube_mesh(device);
        let hud = egui_wgpu::Renderer::new(device, screen.format, Default::default());
        if let Some(err) = pollster::block_on(validation.pop()) {
            return Err(err.to_string());
        }
        Ok(Self {
            times: DrawTimes::default(),
            screen,
            pipelines,
            stage,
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
            avatars: Vec::new(),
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
        let v = voxel::VoxelRenderer::new(&s.device, &s.queue, s.output(), s.mdi, tiles, pack)?;
        let origin = v.pack_origin.clone();
        self.voxel = Some(v);
        self.stage.restart();
        Ok(origin)
    }

    /// 游戏中换着色器包，世界和贴图不重传。失败时返回原因，画面继续用原来那套。
    pub fn set_shader_pack(&mut self, pack: &voxel::pack::ShaderPack) -> Result<(), String> {
        let s = &self.screen;
        if let Some(v) = &mut self.voxel {
            v.set_pack(&s.device, s.output(), pack)?;
            self.stage.restart();
        }
        Ok(())
    }

    /// Chunk renderer, once enabled. Use it to feed meshes.
    pub fn voxels(&mut self) -> Option<(&mut voxel::VoxelRenderer, &wgpu::Device)> {
        let device = &self.screen.device;
        self.voxel.as_mut().map(|v| (v, device))
    }

    pub fn resize(&mut self, size: [u32; 2]) {
        self.screen.resize(size);
    }

    pub fn draw(
        &mut self,
        frame: &Frame<'_>,
        ctx: &egui::Context,
        out: egui::FullOutput,
        file: Option<&Path>,
    ) -> Result<(), String> {
        self.set_egui_textures(&out.textures_delta.set);
        let s = &self.screen;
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
                        depth_slice: None,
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
        self.free_egui_textures(out.textures_delta.free);
        Ok(())
    }
}
