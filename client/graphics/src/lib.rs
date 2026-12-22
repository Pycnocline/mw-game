//! GPU ownership ends here. Render inputs borrow a complete, read-only scene.
mod blit;
mod capture;
mod device;
mod device_select;
mod diagnostics;
mod draw_times;
pub mod effect;
mod geometry;
mod gpu_timer;
pub mod grid;
mod hud_cache;
mod hud_pass;
mod hud_sync;
pub mod lights;
mod motion;
mod pipeline;
pub mod players;
mod post;
mod scene;
mod shafts;
mod stage;
mod targets;
mod upscale;
mod view;
pub mod voxel;

pub use device::GpuReport;
use device::Screen;
pub use draw_times::{DrawDetail, DrawTimes};
use geometry::{cube_mesh, Batch};
pub use gpu_timer::GpuParts;
use mw_scene::scene::Frame;
use pipeline::Passes;
pub use pipeline::DEPTH;
pub use stage::Quality;
use std::path::Path;
use std::time::{Duration, Instant};
pub use upscale::{xess_installed, Method as UpscaleMethod};
pub use voxel::VoxelStats;
use wgpu::*;

pub struct Renderer {
    times: DrawTimes,
    screen: Screen,
    pipelines: Passes,
    stage: stage::Stage,
    shafts: shafts::Shafts,
    mesh: Buffer,
    revision: Option<u64>,
    landscape: Batch,
    casters: Batch,
    structures: Batch,
    moving: Batch,
    avatars: Vec<(mw_scene::scene::Cube, glam::Quat)>,
    hud: egui_wgpu::Renderer,
    hud_cache: hud_cache::HudCache,
    voxel: Option<voxel::VoxelRenderer>,
    /// 高档写线性亮度并走后处理。
    glow: bool,
    /// 装上后主通道分两遍画不透明区块。
    culler: Option<Box<dyn voxel::cull::ChunkCuller>>,
    /// 场景画完后叠加的附加通道。
    effects: Vec<(&'static str, Box<dyn effect::SceneEffect>)>,
    shots: capture::Shots,
    /// 离屏且不存图时画进这里，只有基准会用到。
    scratch: Option<Texture>,
    /// Time of day, 0 = midnight, 0.5 = noon. Drives sky, fog and skylight.
    pub time_of_day: f32,
}

impl Renderer {
    /// 打开窗口。厂商超分算法要在创建设备时准备，所以 `method` 在这里就要给；
    /// 准备不成时照常打开，原因见 [`Renderer::upscale_refused`]。
    pub fn window(
        target: impl Into<SurfaceTarget<'static>>,
        size: [u32; 2],
        compat: bool,
        method: UpscaleMethod,
    ) -> Result<Self, String> {
        Self::new(Screen::open(Some(target.into()), size, compat, method)?)
    }

    /// Screenshots finished or failed since the last call; never waits. Call once a frame.
    pub fn take_shots(&mut self) -> Vec<(std::path::PathBuf, Result<(), String>)> {
        self.shots.poll(&self.screen.device)
    }

    pub fn offscreen(size: [u32; 2], compat: bool) -> Result<Self, String> {
        Self::new(Screen::open(None, size, compat, UpscaleMethod::General)?)
    }

    fn new(screen: Screen) -> Result<Self, String> {
        let device = &screen.device;
        let validation = device.push_error_scope(ErrorFilter::Validation);
        let pipelines = Passes::new(device);
        let stage = stage::Stage::new(device, screen.size, screen.output(), &pipelines.layouts);
        let mesh = cube_mesh(device);
        let shafts = shafts::Shafts::new(device);
        let hud = egui_wgpu::Renderer::new(device, screen.format, Default::default());
        if let Some(err) = pollster::block_on(validation.pop()) {
            return Err(err.to_string());
        }
        Ok(Self {
            times: DrawTimes::default(),
            screen,
            pipelines,
            stage,
            shafts,
            mesh,
            hud,
            hud_cache: Default::default(),
            voxel: None,
            glow: false,
            culler: None,
            effects: Vec::new(),
            shots: Default::default(),
            scratch: None,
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
        let linear = self.glow && pack.caps().linear;
        let output = self.stage.base_output(linear);
        let mut v = voxel::VoxelRenderer::new(&s.device, &s.queue, output, s.mdi, tiles, pack)?;
        let kept = linear && v.caps().linear;
        if kept != linear {
            // 高档不可用，退回了基础档：它只会直接输出显示颜色。
            v.set_output(&s.device, self.stage.base_output(kept))?;
        }
        let passes = &self.pipelines.layouts;
        self.stage.set_linear(&s.device, &s.queue, kept, passes);
        let origin = v.pack_origin.clone();
        self.voxel = Some(v);
        self.stage.restart();
        Ok(origin)
    }

    /// 游戏中换着色器包，世界和贴图不重传。失败时返回原因，画面继续用原来那套。
    pub fn set_shader_pack(&mut self, pack: &voxel::pack::ShaderPack) -> Result<(), String> {
        let s = &self.screen;
        if let Some(v) = &mut self.voxel {
            let linear = self.glow && pack.caps().linear;
            v.set_pack(&s.device, self.stage.base_output(linear), pack)?;
            let passes = &self.pipelines.layouts;
            self.stage.set_linear(&s.device, &s.queue, linear, passes);
            self.stage.restart();
        }
        Ok(())
    }

    /// 高档光影的光晕与自动曝光，默认关；其他档位和资源包自带的着色器不受影响。
    /// 会重编管线，画面停一下。失败时返回原因，继续用原来的。
    pub fn set_glow(&mut self, on: bool) -> Result<(), String> {
        if self.glow == on {
            return Ok(());
        }
        let s = &self.screen;
        if let Some(v) = self.voxel.as_mut().filter(|v| v.caps().linear) {
            v.set_output(&s.device, self.stage.base_output(on))?;
            let passes = &self.pipelines.layouts;
            self.stage.set_linear(&s.device, &s.queue, on, passes);
        }
        self.glow = on;
        Ok(())
    }

    /// 装上不透明区块剔除器。设备不支持间接多绘，或创建时显卡报错，都返回原因并照原样画。
    pub fn set_chunk_culler(
        &mut self,
        make: impl FnOnce(&Device) -> Box<dyn voxel::cull::ChunkCuller>,
    ) -> Result<(), String> {
        let s = &self.screen;
        if !s.mdi {
            return Err("这块显卡不支持间接多绘".into());
        }
        let validation = s.device.push_error_scope(ErrorFilter::Validation);
        let culler = make(&s.device);
        if let Some(e) = pollster::block_on(validation.pop()) {
            return Err(e.to_string());
        }
        self.culler = Some(culler);
        Ok(())
    }

    /// 撤掉剔除器，回到单遍绘制。
    pub fn remove_chunk_culler(&mut self) {
        self.culler = None;
    }

    /// Chunk renderer, once enabled. Use it to feed meshes.
    pub fn voxels(&mut self) -> Option<(&mut voxel::VoxelRenderer, &wgpu::Device)> {
        let device = &self.screen.device;
        self.voxel.as_mut().map(|v| (v, device))
    }

    pub fn resize(&mut self, size: [u32; 2]) {
        self.screen.resize(size);
        self.scratch = None;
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
            .or(self.scratch.as_ref())
        {
            let target = texture.create_view(&Default::default());
            let mut encoder = s.device.create_command_encoder(&Default::default());
            if let Some(t) = &s.timer {
                t.begin(&mut encoder);
            }
            let t1 = Instant::now();
            let earlier = self.scene(&mut encoder, frame, &target);
            let scene = t1.elapsed();
            let t2 = Instant::now();
            let (extra, hud_parts) =
                self.draw_hud(&mut encoder, &target, ctx, out.shapes, out.pixels_per_point);
            let hud = t2.elapsed();
            let s = &self.screen;
            let window = present.as_ref().filter(|_| copy_out).map(|p| &p.texture);
            let readback =
                capture::Shots::record(&s.device, &mut encoder, snapshot.as_ref(), window);
            let wrote = self.screen.timer.as_ref().is_some_and(|t| t.will_write());
            if let Some(t) = &mut self.screen.timer {
                t.end(&mut encoder);
            }
            let s = &self.screen;
            let t3 = Instant::now();
            let last = extra.into_iter().chain([encoder.finish()]);
            s.queue.submit(earlier.into_iter().chain(last));
            let submit = t3.elapsed();
            if let Some(t) = &mut self.screen.timer {
                t.collect(&self.screen.device, wrote);
            }
            let s = &self.screen;
            let t4 = Instant::now();
            if let Some(p) = present {
                p.present();
            }
            let prepare = self
                .voxel
                .as_ref()
                .map_or([Duration::ZERO; 4], |v| v.prepare_times());
            let detail = DrawDetail::of(prepare, hud_parts);
            self.times = DrawTimes::of([acquired, scene, hud, submit, t4.elapsed()], detail);
            if let (Some(readback), Some(path)) = (readback, file) {
                let offscreen = snapshot.is_some();
                self.shots.submitted(&s.device, readback, path, offscreen)?;
            }
        }
        self.free_egui_textures(out.textures_delta.free);
        Ok(())
    }
}
