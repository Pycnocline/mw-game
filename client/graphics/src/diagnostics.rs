//! 渲染器诊断与运行期控制接口。
use crate::{DrawTimes, GpuReport, Renderer, VoxelStats};

impl Renderer {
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

    /// 体素渲染器上一帧的统计信息（读取的是上一帧结果，其中 `Arena` 页数与占用为当前实时值）；未启用体素渲染时为 `None`。
    pub fn voxel_stats(&self) -> Option<VoxelStats> {
        self.voxel.as_ref().map(|v| v.voxel_stats())
    }

    /// 垂直同步开关；关闭时用显卡支持的最快非同步模式。返回当前模式名。
    pub fn set_vsync(&mut self, on: bool) -> String {
        format!("{:?}", self.screen.set_vsync(on))
    }

    /// 当前呈现模式名；离屏渲染没有。
    pub fn present_mode(&self) -> Option<String> {
        self.screen.present_mode().map(|m| format!("{m:?}"))
    }
}
