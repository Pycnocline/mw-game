//! 原生 Metal 渲染后端的跨平台公共数据结构。
use bytemuck::{Pod, Zeroable};

/// 原生 MetalFX 超分模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpscaleMode {
    /// 关闭超分，按输出分辨率或双线性缩放绘制。
    #[default]
    Off,
    /// 使用系统原生 `MTLFXTemporalScaler` 时域超分（倍率越界时自动退回空间超分）。
    MetalFxTemporal,
    /// 使用系统原生 `MTLFXSpatialScaler` 空间超分。
    MetalFxSpatial,
}

/// 体素区块网格顶点布局（后端自有显存格式，独立于其他图形后端）。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct VoxelVertex {
    /// 顶点世界坐标。
    pub position: [f32; 3],
    /// 顶点单位法线。
    pub normal: [f32; 3],
    /// 线性或 sRGB 顶点颜色（RGBA，alpha 保留用于混合或遮罩）。
    pub color: [f32; 4],
    /// 光照通道：`[skylight, blocklight]`，范围 `0.0..=1.0`。
    pub light: [f32; 2],
}

/// 原生 Metal 设备与能力诊断报告。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetalReport {
    /// 图形设备名称（来自 `MTLDevice.name`）。
    pub device_name: String,
    /// 支持的最高 Metal 特性代次（例如 `"Metal4"`、`"Metal3"`）。
    pub metal_family: String,
    /// 支持的最高 Apple GPU 家族（例如 `"Apple10"`、`"Apple9"`）。
    pub apple_gpu_family: String,
    /// 是否为统一内存架构（`hasUnifiedMemory`）。
    pub has_unified_memory: bool,
    /// 建议最大工作集显存（字节，`recommendedMaxWorkingSetSize`）。
    pub recommended_max_working_set_bytes: u64,
    /// 是否支持硬件光线追踪（`supportsRaytracing`）。
    pub supports_raytracing: bool,
    /// 是否支持着色器重心坐标（`supportsShaderBarycentricCoordinates`）。
    pub supports_barycentric_coordinates: bool,
    /// 是否支持 `MTLFXTemporalScaler`。
    pub metalfx_temporal: bool,
    /// 是否支持 `MTLFXSpatialScaler`。
    pub metalfx_spatial: bool,
    /// 是否支持 `MTLFXFrameInterpolator`（macOS 26+）。
    pub metalfx_frame_interpolation: bool,
    /// 是否启用了 `MTLBinaryArchive` 磁盘管线缓存。
    pub binary_archive_enabled: bool,
    /// 是否在启动时成功从磁盘载入已有的 `MTLBinaryArchive`。
    pub binary_archive_loaded: bool,
    /// 磁盘管线缓存路径（若有）。
    pub binary_archive_path: Option<String>,
}

/// 单帧绘制统计结果。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameStats {
    /// 场景实际绘制分辨率。
    pub render_size: [u32; 2],
    /// 最终显示或离屏输出分辨率。
    pub output_size: [u32; 2],
    /// 本帧提交的场景立方体实例数。
    pub cubes_drawn: u32,
    /// 本帧绘制的体素区块数。
    pub chunks_drawn: u32,
    /// 本帧绘制的体素三角形数。
    pub voxel_triangles: u32,
    /// 本帧绘制的界面图元数。
    pub hud_primitives: u32,
    /// 本帧实际生效的超分模式。
    pub upscale_mode: UpscaleMode,
    /// 本帧是否真正执行了 MetalFX 超分。
    pub upscaled: bool,
    /// 本帧是否生成了 MetalFX 插帧画面。
    pub frame_interpolated: bool,
    /// 本帧提交至完成的 GPU 耗时（仅等待完成时有值，毫秒）。
    pub gpu_ms: Option<f32>,
}

/// WGSL 编译为 MSL 后的文本和入口点映射。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledMsl {
    /// 生成的 Metal 着色语言源码。
    pub source: String,
    /// 原 WGSL 入口点名称到 MSL 实际函数名的映射。
    pub entry_points: Vec<(String, String)>,
}

impl CompiledMsl {
    /// 查找指定 WGSL 入口点编译后的 MSL 函数名。
    pub fn msl_name(&self, wgsl_entry: &str) -> Option<&str> {
        self.entry_points
            .iter()
            .find(|(orig, _)| orig == wgsl_entry)
            .map(|(_, msl)| msl.as_str())
    }
}
