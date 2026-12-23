//! 渲染器诊断与运行期控制接口。
use crate::{DrawTimes, GpuReport, Quality, Renderer, UpscaleMethod, VoxelStats};

impl Renderer {
    /// 最近一帧 `draw` 各阶段的 CPU 耗时。
    pub fn draw_times(&self) -> DrawTimes {
        self.times
    }

    /// 最近一帧的 GPU 耗时（毫秒）。设备不支持时间戳查询时为 `None`。
    pub fn gpu_ms(&self) -> Option<f32> {
        Some(self.screen.timer.as_ref()?.last()?.total_ms)
    }

    /// 各绘制步骤的显卡耗时，按绘制顺序；显卡不支持分段计时时为空。
    /// 这一帧没有的步骤不出现；阴影图没重画的帧仍有 `shadow`，耗时接近 0。
    pub fn gpu_passes(&self) -> &[crate::PassTime] {
        let last = self.screen.timer.as_ref().and_then(|t| t.last());
        last.map_or(&[], |r| &r.passes)
    }

    /// 开关每个步骤的顶点、三角形、像素数量统计。会拖慢画面，只在分析时打开，
    /// 打开时的耗时不能当成绩。返回现在是否在统计；显卡或后端不支持时恒为假。
    pub fn set_gpu_counting(&mut self, on: bool) -> bool {
        let timer = self.screen.timer.as_mut();
        timer.is_some_and(|t| t.set_counting(on))
    }

    /// 图形设备现在占用的显存；后端不提供时为 `None`。会遍历全部分配，不要每帧调用。
    pub fn gpu_memory(&self) -> Option<crate::GpuMemory> {
        crate::GpuMemory::of(&self.screen.device)
    }

    /// 交给别的线程去清点显存，不占主线程。
    pub fn memory_probe(&self) -> crate::MemoryProbe {
        crate::MemoryProbe::new(&self.screen.device)
    }

    /// 不透明和半透明区块网格页各自的占用；没有体素渲染器时为 `None`。
    pub fn chunk_pages(&self) -> Option<[crate::PageUse; 2]> {
        self.voxel.as_ref().map(|v| v.page_use())
    }

    /// 开关场景的多重采样（只在不走时域超分时起作用），用于对照它的开销。
    /// 会重编管线。显卡不支持时保持单采样。
    pub fn set_multisample(&mut self, on: bool) -> Result<(), String> {
        let s = &self.screen;
        let samples = if on { s.samples } else { 1 };
        if self.stage.base_output(self.stage.mode()).samples == samples {
            return Ok(());
        }
        let passes = &self.pipelines.layouts;
        self.stage.set_samples(&s.device, samples, passes)?;
        if let Some(v) = &mut self.voxel {
            v.set_output(&s.device, self.stage.base_output(self.stage.mode()))?;
        }
        Ok(())
    }

    /// 场景用的多重采样数，1 为没有。走时域超分时场景恒为单采样。
    pub fn samples(&self) -> u32 {
        self.stage.output().samples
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

    /// 不画帧时也把已排队的网格上传交给显卡，免得暂存内存越积越多。
    pub fn flush(&mut self) {
        self.screen.queue.submit(std::iter::empty());
        let _ = self.screen.device.poll(wgpu::PollType::Poll);
    }

    /// 渲染比例与超分。可以每帧调用；需要新管线时在后台编译，编好前照常出画面。
    pub fn set_quality(&mut self, quality: Quality) {
        self.stage.set_quality(quality);
    }

    /// 实际绘制尺寸，和超分没能启用的原因（没开或正常时为 `None`）。
    pub fn render_size(&self) -> ([u32; 2], Option<&str>) {
        (self.stage.targets.render, self.stage.problem())
    }

    /// 上一帧是否真的走了时域超分；还在后台编译、用不了或窗口太小时为假。
    pub fn upscaling(&self) -> bool {
        self.stage.targets.temporal.is_some()
    }

    /// 装上或撤掉宿主自己的超分算法，当场生效；见 [`crate::UpscalerFactory`]。
    pub fn set_upscaler(&mut self, factory: Option<crate::UpscalerFactory>) {
        self.stage.set_upscaler(factory);
    }

    /// 本帧是不是装上的算法在放大。
    pub fn external_upscaling(&self) -> bool {
        self.stage.external_active()
    }

    /// 装上的算法为什么被撤掉了。
    pub fn upscaler_problem(&self) -> Option<&str> {
        self.stage.upscaler_problem()
    }

    /// 上一帧用的超分算法；没走时域超分时为 `None`。
    pub fn upscale_method(&self) -> Option<UpscaleMethod> {
        self.stage.method()
    }

    /// 刚画的这一帧的扩张运动、可信度和上一帧深度，供插帧一类的功能读取。
    pub fn upscale_guides(&self) -> Option<crate::Guides<'_>> {
        self.stage.guides()
    }

    /// 所选超分算法无法启用，改用其他算法的原因。
    pub fn upscale_refused(&self) -> Option<&str> {
        let early = self.screen.upscalers.refused.as_deref();
        self.stage.refused().or(early)
    }

    /// 当前呈现模式名；离屏渲染没有。
    pub fn present_mode(&self) -> Option<String> {
        self.screen.present_mode().map(|m| format!("{m:?}"))
    }

    /// 离屏基准：之后不带文件名的 `draw` 也完整画一帧，画进一张内部贴图。
    pub fn keep_offscreen_target(&mut self) {
        let s = &self.screen;
        self.scratch = Some(crate::capture::texture(&s.device, s.size, s.format));
    }

    /// 等显卡做完已提交的工作，基准用来隔开相邻两帧。返回后显卡耗时就是刚画的那一帧。
    pub fn wait_idle(&mut self) -> Result<(), String> {
        let s = &mut self.screen;
        s.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| e.to_string())?;
        if let Some(t) = &mut s.timer {
            t.collect(&s.device, false);
        }
        Ok(())
    }
}
