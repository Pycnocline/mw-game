//! 时域放大的统一接口。每种算法是一个实现，换算法不影响场景、运动通道和界面。
use wgpu::*;

mod dilate;
pub mod shared;
#[cfg(target_os = "macos")]
mod system;

pub use shared::Shared;

/// 一帧的输入。颜色在显示空间，深度近处为 0，运动以整幅画面的宽高为单位、指向上一帧、不含抖动。
pub struct Inputs<'a> {
    pub color: &'a Texture,
    pub depth: &'a Texture,
    pub motion: &'a Texture,
    pub reactive: &'a Texture,
    pub result: &'a Texture,
    /// 子像素偏移，单位绘制像素。
    pub jitter: [f32; 2],
    pub near: f32,
    pub far: f32,
    /// 垂直视野，弧度。
    pub fovy: f32,
    /// 距上一帧的毫秒数。
    pub delta_ms: f32,
    /// 锐化强度，0 为不锐化。
    pub sharpness: f32,
    /// 丢掉历史，从这一帧重新累积。
    pub reset: bool,
}

/// 时域放大算法。实现独占自己的历史贴图。
pub trait Upscaler: Send {
    /// 按绘制尺寸和窗口尺寸准备贴图，历史随之清空。
    fn resize(&mut self, queue: &Queue, render: [u32; 2], display: [u32; 2]);

    /// 记录放大命令，结果写进 `result`。出错时不得已记录半截命令。
    ///
    /// 有的算法只能写进自己的命令缓冲，这时把它返回；调用方须把它排在 `encoder`
    /// 已录内容之后、后续内容之前提交。
    fn record(
        &mut self,
        encoder: &mut CommandEncoder,
        inputs: &Inputs<'_>,
    ) -> Result<Option<CommandBuffer>, String>;
}

/// 这台设备为什么用不了时域放大；`None` 表示有算法可用。
pub fn missing(device: &Device, backend: Backend) -> Option<&'static str> {
    #[cfg(target_os = "macos")]
    if backend == Backend::Metal {
        return system::System::missing(device);
    }
    Shared::missing(device, backend)
}

/// 按图形后端选一种算法并备好。先用 [`missing`] 确认可用。
pub fn create(
    device: &Device,
    queue: &Queue,
    backend: Backend,
) -> Result<Box<dyn Upscaler>, String> {
    #[cfg(target_os = "macos")]
    if backend == Backend::Metal {
        return Ok(Box::new(system::System::new(device)?));
    }
    debug_assert_eq!(backend, Backend::Vulkan);
    Ok(Box::new(Shared::new(device, queue)?))
}
