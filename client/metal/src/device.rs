//! 原生 Metal 设备、命令队列、能力探测与 `MTLBinaryArchive` 磁盘管线缓存。
use std::path::{Path, PathBuf};

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::{NSArray, NSString, NSURL};
use objc2_metal::{
    MTLBinaryArchive, MTLBinaryArchiveDescriptor, MTLCommandBuffer, MTLCommandQueue,
    MTLCreateSystemDefaultDevice, MTLDevice, MTLGPUFamily, MTLRenderPipelineDescriptor,
    MTLRenderPipelineState,
};

use crate::metalfx;
use crate::types::MetalReport;

/// 封装原生 `MTLDevice`、`MTLCommandQueue` 与可选的 `MTLBinaryArchive`。
pub(crate) struct MetalDevice {
    pub(crate) raw: Retained<ProtocolObject<dyn MTLDevice>>,
    pub(crate) queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
    pub(crate) archive: Option<Retained<ProtocolObject<dyn MTLBinaryArchive>>>,
    pub(crate) archive_path: Option<PathBuf>,
    pub(crate) report: MetalReport,
}

impl MetalDevice {
    /// 打开系统默认 Metal 设备，探测硬件家族与 MetalFX 支持，并按需加载磁盘管线缓存。
    pub(crate) fn open(archive_path: Option<&Path>) -> Result<Self, String> {
        let raw =
            MTLCreateSystemDefaultDevice().ok_or_else(|| "未找到可用的 Metal 设备".to_string())?;
        let queue = raw
            .newCommandQueue()
            .ok_or_else(|| "创建 MTLCommandQueue 失败".to_string())?;

        let (archive, archive_loaded) = open_binary_archive(&raw, archive_path);
        let fx_caps = metalfx::probe_support(&raw);
        let report = MetalReport {
            device_name: raw.name().to_string(),
            metal_family: probe_metal_family(&raw),
            apple_gpu_family: probe_apple_family(&raw),
            has_unified_memory: raw.hasUnifiedMemory(),
            recommended_max_working_set_bytes: raw.recommendedMaxWorkingSetSize(),
            supports_raytracing: raw.supportsRaytracing(),
            supports_barycentric_coordinates: raw.supportsShaderBarycentricCoordinates(),
            metalfx_temporal: fx_caps.temporal,
            metalfx_spatial: fx_caps.spatial,
            metalfx_frame_interpolation: fx_caps.frame_interpolation,
            binary_archive_enabled: archive.is_some(),
            binary_archive_loaded: archive_loaded,
            binary_archive_path: archive_path.map(|p| p.display().to_string()),
        };

        Ok(Self {
            raw,
            queue,
            archive,
            archive_path: archive_path.map(Path::to_path_buf),
            report,
        })
    }

    /// 将管线描述符绑定到 `MTLBinaryArchive`（若启用），编译并返回管线状态，
    /// 同时把新编译的函数写入归档以便后续持久化。
    pub(crate) fn create_render_pipeline(
        &self,
        desc: &MTLRenderPipelineDescriptor,
    ) -> Result<Retained<ProtocolObject<dyn MTLRenderPipelineState>>, String> {
        if let Some(archive) = &self.archive {
            let list = NSArray::from_slice(&[archive.as_ref()]);
            desc.setBinaryArchives(Some(&list));
        }
        let pso = self
            .raw
            .newRenderPipelineStateWithDescriptor_error(desc)
            .map_err(|e| format!("创建 MTLRenderPipelineState 失败: {e}"))?;
        if let Some(archive) = &self.archive {
            // 已存在或无法缓存时不影响正常绘制。
            let _ = archive.addRenderPipelineFunctionsWithDescriptor_error(desc);
        }
        Ok(pso)
    }

    /// 把当前 `MTLBinaryArchive` 序列化到磁盘文件。
    pub(crate) fn save_binary_archive(&self, path: &Path) -> Result<(), String> {
        let Some(archive) = &self.archive else {
            return Err("当前设备未启用 MTLBinaryArchive".into());
        };
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("创建管线缓存目录失败: {e}"))?;
            }
        }
        let url = path_to_file_url(path);
        archive
            .serializeToURL_error(&url)
            .map_err(|e| format!("保存 MTLBinaryArchive 失败: {e}"))
    }

    /// 若初始化时配置了磁盘缓存路径，则将当前归档落盘。
    pub(crate) fn persist_archive_if_configured(&self) {
        if let Some(path) = &self.archive_path {
            let _ = self.save_binary_archive(path);
        }
    }

    /// 提交空命令缓冲并阻塞直到 GPU 完成先前全部命令。
    pub(crate) fn wait_idle(&self) {
        if let Some(cmd) = self.queue.commandBuffer() {
            cmd.commit();
            cmd.waitUntilCompleted();
        }
    }
}

fn open_binary_archive(
    device: &ProtocolObject<dyn MTLDevice>,
    path: Option<&Path>,
) -> (Option<Retained<ProtocolObject<dyn MTLBinaryArchive>>>, bool) {
    let desc = MTLBinaryArchiveDescriptor::new();
    if let Some(p) = path.filter(|p| p.exists()) {
        let url = path_to_file_url(p);
        desc.setUrl(Some(&url));
        if let Ok(loaded) = device.newBinaryArchiveWithDescriptor_error(&desc) {
            return (Some(loaded), true);
        }
    }
    let fresh_desc = MTLBinaryArchiveDescriptor::new();
    match device.newBinaryArchiveWithDescriptor_error(&fresh_desc) {
        Ok(empty) => (Some(empty), false),
        Err(_) => (None, false),
    }
}

fn path_to_file_url(path: &Path) -> Retained<NSURL> {
    let text = path.to_string_lossy();
    let ns = NSString::from_str(&text);
    NSURL::fileURLWithPath(&ns)
}

fn probe_metal_family(device: &ProtocolObject<dyn MTLDevice>) -> String {
    if device.supportsFamily(MTLGPUFamily::Metal4) {
        "Metal4".into()
    } else if device.supportsFamily(MTLGPUFamily::Metal3) {
        "Metal3".into()
    } else if device.supportsFamily(MTLGPUFamily::Common3) {
        "Common3".into()
    } else if device.supportsFamily(MTLGPUFamily::Common2) {
        "Common2".into()
    } else {
        "Common1".into()
    }
}

fn probe_apple_family(device: &ProtocolObject<dyn MTLDevice>) -> String {
    let families = [
        (MTLGPUFamily::Apple10, "Apple10"),
        (MTLGPUFamily::Apple9, "Apple9"),
        (MTLGPUFamily::Apple8, "Apple8"),
        (MTLGPUFamily::Apple7, "Apple7"),
        (MTLGPUFamily::Apple6, "Apple6"),
    ];
    for (fam, name) in families {
        if device.supportsFamily(fam) {
            return name.into();
        }
    }
    if device.supportsFamily(MTLGPUFamily::Mac2) {
        "Mac2".into()
    } else {
        "Unknown".into()
    }
}
