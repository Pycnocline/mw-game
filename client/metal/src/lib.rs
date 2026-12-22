//! 原生 macOS Metal 渲染后端（`mw-metal`）。
//!
//! 本模块遵循[决策 0003](../../docs/decisions/0003-native-client.md) 的五条架构原则与并行后端路线：
//! 与默认渲染器互不引用、零 `wgpu`/`winit` 耦合，共享 `mw-scene` 帧描述与逻辑修订号，
//! 独占全部原生 Metal 显存资源、`MTLBinaryArchive` 管线缓存与单命令缓冲 MetalFX 管线。
#![warn(missing_docs)]

#[cfg(target_os = "macos")]
mod backend;
#[cfg(target_os = "macos")]
mod device;
#[cfg(target_os = "macos")]
mod hud;
#[cfg(target_os = "macos")]
mod metalfx;
#[cfg(target_os = "macos")]
mod scene;
#[cfg(target_os = "macos")]
mod shader;
#[cfg(not(target_os = "macos"))]
mod stub;
#[cfg(target_os = "macos")]
mod surface;
#[cfg(target_os = "macos")]
mod targets;
mod types;
#[cfg(target_os = "macos")]
mod voxel;

use std::path::Path;

use mw_scene::scene::Frame;
use raw_window_handle::HasWindowHandle;

#[cfg(target_os = "macos")]
use self::backend::Backend;
#[cfg(not(target_os = "macos"))]
use self::stub::Backend;

pub use self::types::{CompiledMsl, FrameStats, MetalReport, UpscaleMode, VoxelVertex};

/// 将 WGSL 源码通过 `naga` 编译为 MSL 源码（非 macOS 平台返回不支持错误）。
pub fn compile_wgsl_to_msl(source: &str) -> Result<CompiledMsl, String> {
    #[cfg(target_os = "macos")]
    {
        self::shader::compile_wgsl_to_msl(source)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = source;
        Err("原生 Metal 后端仅支持 macOS".into())
    }
}

/// 在系统默认 Metal 设备上将 WGSL 源码编译并验证为实机 `MTLLibrary`。
pub fn validate_wgsl_on_metal(source: &str) -> Result<CompiledMsl, String> {
    #[cfg(target_os = "macos")]
    {
        let dev = self::device::MetalDevice::open(None)?;
        let compiled = self::shader::compile_library(&dev.raw, source, &[])?;
        Ok(compiled.msl)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = source;
        Err("原生 Metal 后端仅支持 macOS".into())
    }
}

/// 原生 Metal 渲染器入口，可供桌面宿主经 `--backend=metal` 选用。
pub struct Renderer {
    inner: Backend,
}

impl Renderer {
    /// 打开绑定到原生窗口句柄（`CAMetalLayer`）的 Metal 渲染器。
    pub fn window<W: HasWindowHandle>(
        handle: &W,
        size: [u32; 2],
        vsync: bool,
    ) -> Result<Self, String> {
        Self::window_with_archive(handle, size, vsync, None)
    }

    /// 打开绑定到原生窗口句柄并启用 `MTLBinaryArchive` 磁盘缓存的 Metal 渲染器。
    pub fn window_with_archive<W: HasWindowHandle>(
        handle: &W,
        size: [u32; 2],
        vsync: bool,
        archive_path: Option<&Path>,
    ) -> Result<Self, String> {
        Ok(Self {
            inner: Backend::window(handle, size, vsync, archive_path)?,
        })
    }

    /// 打开离屏 Metal 渲染器（适用于 `--snapshot` 截图与自动化 GPU 测试）。
    pub fn offscreen(size: [u32; 2]) -> Result<Self, String> {
        Self::offscreen_with_archive(size, None)
    }

    /// 打开离屏 Metal 渲染器并指定可选的 `MTLBinaryArchive` 磁盘管线缓存路径。
    pub fn offscreen_with_archive(
        size: [u32; 2],
        archive_path: Option<&Path>,
    ) -> Result<Self, String> {
        Ok(Self {
            inner: Backend::offscreen(size, archive_path)?,
        })
    }

    /// 调整窗口或离屏渲染目标尺寸。
    pub fn resize(&mut self, size: [u32; 2]) {
        self.inner.resize(size);
    }

    /// 开关窗口垂直同步（`CAMetalLayer.displaySyncEnabled`）。
    pub fn set_vsync(&mut self, on: bool) {
        self.inner.set_vsync(on);
    }

    /// 配置渲染缩放比例（`0.25..=1.0`）与原生 MetalFX 超分模式。
    pub fn set_upscale(&mut self, scale: f32, mode: UpscaleMode) {
        self.inner.set_upscale(scale, mode);
    }

    /// 开关原生 MetalFX 帧插值（需要 macOS 26+ 与支持的设备）。
    pub fn set_frame_interpolation(&mut self, on: bool) -> Result<(), String> {
        self.inner.set_frame_interpolation(on)
    }

    /// 设置当前昼夜时间（`0.0..=1.0`，`0.5` 为正午）。
    pub fn set_time_of_day(&mut self, t: f32) {
        self.inner.set_time_of_day(t);
    }

    /// 上传或替换体素区块网格；若修订号不高于已存版本则忽略（遵守决策 0003 原则 3）。
    pub fn upload_chunk(
        &mut self,
        key: [i32; 3],
        revision: u64,
        vertices: &[VoxelVertex],
        indices: &[u32],
    ) -> bool {
        self.inner.upload_chunk(key, revision, vertices, indices)
    }

    /// 移除指定坐标的体素区块网格并释放其原生 `MTLBuffer`。
    pub fn remove_chunk(&mut self, key: [i32; 3]) -> bool {
        self.inner.remove_chunk(key)
    }

    /// 在单条 `MTLCommandBuffer` 内完成场景、体素、MetalFX 与 `egui` 界面绘制；
    /// 提供 `snapshot` 路径时会等待 GPU 完成并将结果写出为 PNG。
    pub fn draw(
        &mut self,
        frame: &Frame<'_>,
        ctx: &egui::Context,
        out: egui::FullOutput,
        snapshot: Option<&Path>,
    ) -> Result<FrameStats, String> {
        self.inner.draw(frame, ctx, out, snapshot)
    }

    /// 返回设备能力、GPU 家族、MetalFX 与管线缓存诊断报告。
    pub fn report(&self) -> &MetalReport {
        self.inner.report()
    }

    /// 阻塞等待先前已提交的 GPU 命令全部执行完毕。
    pub fn wait_idle(&self) {
        self.inner.wait_idle();
    }

    /// 返回当前输出目标尺寸。
    pub fn size(&self) -> [u32; 2] {
        self.inner.size()
    }

    /// 返回当前场景内部绘制尺寸（开启超分时小于输出尺寸）。
    pub fn render_size(&self) -> [u32; 2] {
        self.inner.render_size()
    }

    /// 返回当前请求的超分模式。
    pub fn upscale_mode(&self) -> UpscaleMode {
        self.inner.upscale_mode()
    }

    /// 返回当前是否开启了原生帧插值。
    pub fn frame_interpolation(&self) -> bool {
        self.inner.frame_interpolation()
    }

    /// 返回当前常驻显存的体素区块数量。
    pub fn chunk_count(&self) -> usize {
        self.inner.chunk_count()
    }

    /// 手动将当前 `MTLBinaryArchive` 管线缓存保存到指定路径。
    pub fn save_pipeline_archive(&self, path: &Path) -> Result<(), String> {
        self.inner.save_pipeline_archive(path)
    }

    /// 若最近一帧执行了原生帧插值，回读其 RGBA8 像素数据供验证或截图使用。
    pub fn read_interpolated_rgba(&self) -> Result<Option<(u32, u32, Vec<u8>)>, String> {
        self.inner.read_interpolated_rgba()
    }
}
