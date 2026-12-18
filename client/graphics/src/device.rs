use crate::pipeline::{attachment, DEPTH};
use wgpu::*;

pub struct Screen {
    pub device: Device,
    pub queue: Queue,
    pub size: [u32; 2],
    pub format: TextureFormat,
    pub samples: u32,
    pub color: Option<TextureView>,
    pub depth: TextureView,
    surface: Option<(Surface<'static>, SurfaceConfiguration)>,
}

impl Screen {
    pub fn open(
        target: Option<SurfaceTarget<'static>>,
        size: [u32; 2],
        compat: bool,
    ) -> Result<Self, String> {
        let backends = if cfg!(target_os = "macos") {
            Backends::METAL
        } else if cfg!(windows) && compat {
            Backends::DX12
        } else {
            Backends::VULKAN | Backends::DX12
        };
        let instance = Instance::new(&InstanceDescriptor {
            backends,
            ..Default::default()
        });
        let surface = target
            .map(|t| instance.create_surface(t))
            .transpose()
            .map_err(|e| e.to_string())?;
        let mut choices = instance.enumerate_adapters(backends);
        choices.retain(|a| surface.as_ref().is_none_or(|s| a.is_surface_supported(s)));
        choices.sort_by_key(|adapter| {
            let info = adapter.get_info();
            (
                info.device_type == DeviceType::Cpu,
                info.backend == Backend::Dx12,
                info.device_type != DeviceType::DiscreteGpu,
            )
        });
        let (adapter, device, queue) = choices
            .into_iter()
            .find_map(|adapter| {
                // 方块贴图一块一层放进纹理数组，默认的 256 层不够用，按显卡能给的来要，
                // 上限 2048；再多的贴图要分页（见 voxel::textures）。
                let desc = DeviceDescriptor {
                    required_limits: Limits {
                        max_texture_array_layers: adapter
                            .limits()
                            .max_texture_array_layers
                            .clamp(256, 2048),
                        ..Limits::default()
                    },
                    ..DeviceDescriptor::default()
                };
                match pollster::block_on(adapter.request_device(&desc, None)) {
                    Ok((device, queue)) => Some((adapter, device, queue)),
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
        let surface = if let Some(s) = surface {
            let mut config = s
                .get_default_config(&adapter, size[0], size[1])
                .ok_or("无法配置窗口")?;
            let caps = s.get_capabilities(&adapter);
            format = caps
                .formats
                .into_iter()
                .find(|f| matches!(f, TextureFormat::Bgra8Unorm | TextureFormat::Rgba8Unorm))
                .unwrap_or(config.format);
            config.format = format;
            config.present_mode = PresentMode::AutoVsync;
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
        let color = multisample.then(|| attachment(&device, size, format, samples, false));
        let depth = attachment(&device, size, DEPTH, samples, false);
        Ok(Self {
            device,
            queue,
            size,
            format,
            samples,
            color,
            depth,
            surface,
        })
    }

    pub fn resize(&mut self, size: [u32; 2]) {
        let size = size.map(|v| v.clamp(1, self.device.limits().max_texture_dimension_2d));
        if size == self.size {
            return;
        }
        self.size = size;
        self.depth = attachment(&self.device, size, DEPTH, self.samples, false);
        self.color = (self.samples > 1)
            .then(|| attachment(&self.device, size, self.format, self.samples, false));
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
        match surface.get_current_texture() {
            Ok(t) => Ok(Some(t)),
            Err(SurfaceError::Lost | SurfaceError::Outdated) => {
                surface.configure(&self.device, config);
                Ok(None)
            }
            Err(SurfaceError::Timeout) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }
}
