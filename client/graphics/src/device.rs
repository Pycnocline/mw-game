use crate::device_select::{pick_mode, supports_mdi, OPTIONAL_FEATURES};
use crate::pipeline::{Output, DEPTH};
use crate::upscale::shared::{FEATURES as UPSCALE, STORAGE_TEXTURES};
use crate::upscale::{open_device, Method, Source};
use wgpu::*;

/// 显卡与图形后端的详细参数，供诊断工具记录。不依赖任何遥测库。
#[derive(Clone, Debug, Default)]
pub struct GpuReport {
    pub name: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub device_type: String,
    pub backend: String,
    pub driver: String,
    pub driver_info: String,
    /// 只在通道内用的画面（多重采样颜色、深度）能不占显存，常见于手机和核显。
    pub transient_saves_memory: bool,
    /// 设备上限与实际选择，如最大纹理边长、多重采样数、表面格式。
    pub details: Vec<(String, String)>,
}

pub struct Screen {
    pub gpu: GpuReport,
    pub timer: Option<crate::gpu_timer::GpuTimer>,
    pub mdi: bool,
    pub device: Device,
    pub queue: Queue,
    pub size: [u32; 2],
    pub format: TextureFormat,
    pub samples: u32,
    /// 这台设备能用的超分算法。
    pub upscalers: Source,
    surface: Option<(Surface<'static>, SurfaceConfiguration)>,
    /// Present modes the surface supports, for choosing among them later.
    modes: Vec<PresentMode>,
}

impl Screen {
    pub fn open(
        target: Option<SurfaceTarget<'static>>,
        size: [u32; 2],
        compat: bool,
        method: Method,
    ) -> Result<Self, String> {
        let backends = if cfg!(target_os = "macos") {
            Backends::METAL
        } else if cfg!(windows) && compat {
            Backends::DX12
        } else {
            Backends::VULKAN | Backends::DX12
        };
        let instance = Instance::new(InstanceDescriptor {
            backends,
            // DX12 靠此通道把 first_instance 写入着色器可见的根常量，发布构建也必须开启。
            flags: InstanceFlags::default() | InstanceFlags::VALIDATION_INDIRECT_CALL,
            ..InstanceDescriptor::new_without_display_handle()
        });
        let surface = target
            .map(|t| instance.create_surface(t))
            .transpose()
            .map_err(|e| e.to_string())?;
        let mut choices = pollster::block_on(instance.enumerate_adapters(backends));
        choices.retain(|a| surface.as_ref().is_none_or(|s| a.is_surface_supported(s)));
        choices.sort_by_key(|adapter| {
            let info = adapter.get_info();
            (
                info.device_type == DeviceType::Cpu,
                info.backend == Backend::Dx12,
                info.device_type != DeviceType::DiscreteGpu,
            )
        });
        let (adapter, device, queue, upscalers) = choices
            .into_iter()
            .find_map(|adapter| {
                // 方块贴图一块一层放进纹理数组，默认的 256 层不够用，按显卡能给的来要，
                // 上限 2048；再多的贴图要分页（见 voxel::textures）。
                let desc = DeviceDescriptor {
                    required_features: adapter.features() & OPTIONAL_FEATURES.union(UPSCALE),
                    required_limits: Limits {
                        max_texture_array_layers: adapter
                            .limits()
                            .max_texture_array_layers
                            .clamp(256, 2048),
                        // 区块网格和原点缓冲按显卡能给的要，默认值只有 256 MB / 128 MB。
                        max_buffer_size: adapter.limits().max_buffer_size,
                        max_storage_buffer_binding_size: adapter
                            .limits()
                            .max_storage_buffer_binding_size,
                        // 时域超分的一步要同时写很多张贴图，默认只许 4 张。
                        max_storage_textures_per_shader_stage: adapter
                            .limits()
                            .max_storage_textures_per_shader_stage
                            .min(STORAGE_TEXTURES),
                        ..Limits::default()
                    },
                    ..DeviceDescriptor::default()
                };
                match open_device(&adapter, &desc, method) {
                    Ok((device, queue, source)) => Some((adapter, device, queue, source)),
                    Err(e) => {
                        eprintln!("设备初始化失败 {e}");
                        None
                    }
                }
            })
            .ok_or("没有可用的图形设备，请检查显卡驱动")?;
        let limits = device.limits();
        let size = size.map(|v| v.clamp(1, limits.max_texture_dimension_2d));
        let mut format = TextureFormat::Rgba8Unorm;
        let mut modes = Vec::new();
        let surface = if let Some(s) = surface {
            let mut config = s
                .get_default_config(&adapter, size[0], size[1])
                .ok_or("无法配置窗口")?;
            let caps = s.get_capabilities(&adapter);
            let formats = caps.formats.clone();
            format = formats
                .into_iter()
                .find(|f| matches!(f, TextureFormat::Bgra8Unorm | TextureFormat::Rgba8Unorm))
                .unwrap_or(config.format);
            config.format = format;
            // Screenshots copy the drawn frame out of the surface texture.
            if caps.usages.contains(TextureUsages::COPY_SRC) {
                config.usage |= TextureUsages::COPY_SRC;
            }
            modes = caps.present_modes;
            config.present_mode = pick_mode(true, &modes);
            s.configure(&device, &config);
            Some((s, config))
        } else {
            None
        };
        let multisample = !compat
            && [format, DEPTH].iter().all(|f| {
                adapter
                    .get_texture_format_features(*f)
                    .flags
                    .sample_count_supported(4)
            });
        let samples = if multisample { 4 } else { 1 };
        let info = adapter.get_info();
        eprintln!(
            "{} {:?} · {} · {}×{} · MSAA {samples}",
            info.name, info.backend, info.driver_info, size[0], size[1]
        );
        let l = device.limits();
        let gpu = GpuReport {
            name: info.name.clone(),
            vendor_id: info.vendor,
            device_id: info.device,
            device_type: format!("{:?}", info.device_type).to_lowercase(),
            backend: format!("{:?}", info.backend).to_lowercase(),
            driver: info.driver.clone(),
            driver_info: info.driver_info.clone(),
            transient_saves_memory: info.transient_saves_memory,
            details: vec![
                ("surface_format".into(), format!("{format:?}")),
                ("msaa_samples".into(), samples.to_string()),
                (
                    "present_mode".into(),
                    format!("{:?}", pick_mode(true, &modes)),
                ),
                (
                    "max_texture_2d".into(),
                    l.max_texture_dimension_2d.to_string(),
                ),
                (
                    "max_texture_array_layers".into(),
                    l.max_texture_array_layers.to_string(),
                ),
                ("max_buffer_size".into(), l.max_buffer_size.to_string()),
                ("max_bind_groups".into(), l.max_bind_groups.to_string()),
                (
                    "max_compute_workgroup_storage".into(),
                    l.max_compute_workgroup_storage_size.to_string(),
                ),
            ],
        };
        let timer = crate::gpu_timer::GpuTimer::new(&device, &queue, info.backend);
        let mdi = supports_mdi(
            device.features(),
            adapter.get_downlevel_capabilities().flags,
            adapter.limits().max_storage_buffers_per_shader_stage,
            std::env::var_os("MW_NO_MDI").is_some(),
        );
        let mut gpu = gpu;
        gpu.details
            .push(("gpu_timestamps".into(), timer.is_some().to_string()));
        gpu.details
            .push(("multi_draw_indirect".into(), mdi.to_string()));
        Ok(Self {
            gpu,
            timer,
            mdi,
            device,
            queue,
            size,
            format,
            samples,
            upscalers,
            surface,
            modes,
        })
    }

    /// 直接画到窗口时的颜色格式和采样数。
    pub fn output(&self) -> Output {
        Output {
            format: self.format,
            samples: self.samples,
        }
    }

    /// Whether the window frame can be copied out for a screenshot.
    pub fn can_copy_surface(&self) -> bool {
        self.surface
            .as_ref()
            .is_some_and(|(_, c)| c.usage.contains(TextureUsages::COPY_SRC))
    }

    /// Switches between synchronised presentation and the fastest unsynchronised
    /// mode the surface offers. Returns the mode now in use.
    pub fn set_vsync(&mut self, on: bool) -> PresentMode {
        let mode = pick_mode(on, &self.modes);
        if let Some((surface, config)) = &mut self.surface {
            if config.present_mode != mode {
                config.present_mode = mode;
                surface.configure(&self.device, config);
            }
            return config.present_mode;
        }
        mode
    }

    pub fn present_mode(&self) -> Option<PresentMode> {
        self.surface.as_ref().map(|(_, c)| c.present_mode)
    }

    pub fn resize(&mut self, size: [u32; 2]) {
        let size = size.map(|v| v.clamp(1, self.device.limits().max_texture_dimension_2d));
        if size == self.size {
            return;
        }
        self.size = size;
        if let Some((surface, config)) = &mut self.surface {
            config.width = size[0];
            config.height = size[1];
            surface.configure(&self.device, config);
        }
    }

    pub fn acquire(&self) -> Result<Option<SurfaceTexture>, String> {
        let Some((surface, config)) = &self.surface else {
            return Ok(None);
        };
        use CurrentSurfaceTexture as Frame;
        match surface.get_current_texture() {
            Frame::Success(t) | Frame::Suboptimal(t) => Ok(Some(t)),
            Frame::Lost | Frame::Outdated => {
                surface.configure(&self.device, config);
                Ok(None)
            }
            Frame::Timeout | Frame::Occluded => Ok(None),
            Frame::Validation => Err("获取窗口帧时图形校验失败".into()),
        }
    }
}
