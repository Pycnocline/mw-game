//! GPU ownership ends here. Render inputs borrow a complete, read-only scene.
mod blit;
mod capture;
mod device;
mod device_select;
mod diagnostics;
mod draw_times;
pub mod effect;
pub mod framegen;
mod geometry;
mod gpu_timer;
pub mod grid;
mod hud_cache;
mod hud_pass;
mod hud_sync;
pub mod lights;
mod memory;
mod monitor;
mod motion;
pub mod origin;
pub mod peek;
mod pipeline;
pub mod players;
mod post;
mod room;
mod scene;
#[cfg(test)]
mod shader_catalog_tests;
pub mod shader_check;
mod shading;
mod shafts;
mod stage;
mod targets;
#[cfg(feature = "training-capture")]
pub mod training;
mod upscale;
mod view;
pub mod viewmodel;
pub mod voxel;

pub use device::GpuReport;
use device::Screen;
pub use draw_times::{DrawDetail, DrawTimes};
use geometry::{cube_mesh, Batch};
pub use gpu_timer::{PassCounts, PassTime};
pub use memory::{GpuMemory, MemoryProbe, MemoryUse, PageUse};
use mw_scene::scene::Frame;
use pipeline::Passes;
pub use pipeline::DEPTH;
pub use room::top_bytes;
pub use shading::DepthBlur;
pub use stage::Quality;
use std::path::Path;
use std::time::{Duration, Instant};
pub use upscale::{xess_installed, Guides, Method as UpscaleMethod};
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
    /// 最高档的景深。
    depth_blur: DepthBlur,
    /// 装上后主通道分两遍画不透明区块。
    culler: Option<Box<dyn voxel::cull::ChunkCuller>>,
    /// 场景画完后叠加的附加通道。
    effects: Vec<(&'static str, Box<dyn effect::SceneEffect>)>,
    /// 相机周围的体素网格，有人要读时才建，见 [`grid::GridWriter`]。
    grid: Option<grid::VoxelGrid>,
    tracing: grid::Tracing,
    /// 装上后两张真实帧之间多送一张生成的画面。
    generation: Option<framegen::Generation>,
    generation_problem: Option<String>,
    shots: capture::Shots,
    peek: peek::Peeking,
    /// 显卡坐标的原点，见 [`origin`]。
    origin: origin::Origin,
    /// 第一人称的手。
    hand: viewmodel::ViewModel,
    monitors: monitor::Monitors,
    /// 离屏且不存图时画进这里，只有基准会用到。
    scratch: Option<Texture>,
    #[cfg(feature = "training-capture")]
    probe: Option<training::Probe>,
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
            depth_blur: DepthBlur::Off,
            culler: None,
            effects: Vec::new(),
            grid: None,
            tracing: grid::Tracing::default(),
            generation: None,
            generation_problem: None,
            shots: Default::default(),
            peek: Default::default(),
            origin: Default::default(),
            hand: Default::default(),
            monitors: Default::default(),
            scratch: None,
            #[cfg(feature = "training-capture")]
            probe: None,
            time_of_day: 0.45,
            revision: None,
            landscape: Batch::default(),
            casters: Batch::default(),
            structures: Batch::default(),
            moving: Batch::default(),
            avatars: Vec::new(),
        })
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
        self.follow(frame.eye);
        self.set_egui_textures(&out.textures_delta.set);
        let t0 = Instant::now();
        // 装了生成器时窗口画面在呈现线程手里，这里画进一份待送出的贴图。
        let (clean, queued) = self.begin_generation().unzip();
        let queued = queued.flatten();
        let s = &self.screen;
        let present = s.acquire()?;
        let window = queued.as_ref().or(present.as_ref().map(|p| &p.texture));
        let acquired = t0.elapsed();
        mw_trace::past("draw.acquire", t0, t0 + acquired);
        // Window frames are copied out once drawn; offscreen tools draw into their own texture.
        let snapshot = file
            .filter(|_| window.is_none())
            .map(|_| capture::texture(&s.device, s.size, s.format));
        let copy_out = self.shots.window_copy(
            file,
            window.is_some(),
            queued.is_some() || s.can_copy_surface(),
        );
        if let Some(texture) = snapshot.as_ref().or(window).or(self.scratch.as_ref()) {
            let target = texture.create_view(&Default::default());
            let mut encoder = s.device.create_command_encoder(&Default::default());
            let t1 = Instant::now();
            if let Some(t) = &s.timer {
                t.begin(&mut encoder);
            }
            let cubes = origin::Cubes::new(self.origin, frame);
            let local = cubes.frame(self.origin, frame);
            let mut earlier = self.scene(&mut encoder, &local, clean.as_ref().unwrap_or(&target));
            let made = self.generate(&mut encoder, &mut earlier, &local, &target);
            self.draw_hand(&mut encoder, [Some(&target), made.as_ref()]);
            let scene = t1.elapsed();
            mw_trace::past("draw.scene", t1, t1 + scene);
            let t2 = Instant::now();
            let (extra, hud_parts) = self.draw_hud(
                &mut encoder,
                (&target, made.as_ref()),
                ctx,
                out.shapes,
                out.pixels_per_point,
            );
            let hud = t2.elapsed();
            let s = &self.screen;
            let window = window.filter(|_| copy_out);
            let readback =
                capture::Shots::record(&s.device, &mut encoder, snapshot.as_ref(), window);
            let wrote = self.screen.timer.as_ref().is_some_and(|t| t.will_write());
            if let Some(t) = &mut self.screen.timer {
                t.end(&mut encoder, "hud");
            }
            let turn = self.wait_turn();
            let s = &self.screen;
            let t3 = Instant::now();
            let last = extra.into_iter().chain([encoder.finish()]);
            let index = s.queue.submit(earlier.into_iter().chain(last));
            s.backlog.submitted(index);
            let submit = t3.elapsed();
            mw_trace::past("draw.submit", t3, t3 + submit);
            if let Some(t) = &mut self.screen.timer {
                t.collect(&self.screen.device, wrote);
            }
            let t4 = Instant::now();
            if let Some(p) = present {
                p.present();
            }
            self.finish_generation();
            let present = t4.elapsed();
            mw_trace::past("draw.present", t4, t4 + present);
            let s = &self.screen;
            let prepare = self
                .voxel
                .as_ref()
                .map_or([Duration::ZERO; 4], |v| v.prepare_times());
            let detail = DrawDetail::of(prepare, hud_parts);
            self.times = DrawTimes::of([acquired + turn, scene, hud, submit, present], detail);
            if let (Some(readback), Some(path)) = (readback, file) {
                let offscreen = snapshot.is_some();
                self.shots.submitted(&s.device, readback, path, offscreen)?;
            }
        }
        self.free_egui_textures(out.textures_delta.free);
        Ok(())
    }
}
