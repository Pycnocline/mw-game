//! 高档的立体云：三维噪声贴图、三分之一分辨率云图和画它的通道。着色器在 `shaders/clouds.wgsl`。
//! 贴图和阴影图同在第 3 组；低档不画立体云，绑一像素的占位图。
use super::effects::Effects;
use super::mirror::Mirror;
use super::VoxelRenderer;
use std::sync::OnceLock;
use wgpu::*;

mod grains;
pub(super) use grains::Clock;
mod noise;
mod pipeline;
pub(super) use pipeline::cloud_pipeline;

/// 云图的格式：已乘覆盖率的显示颜色和覆盖率。
pub(super) const SHEET: TextureFormat = TextureFormat::Rgba16Float;
/// 云的远近和快慢，与云图同样大，最高档才有。运动信息通道读它。
pub(super) const PACE: TextureFormat = TextureFormat::Rg16Float;
/// 云图比画面缩小几倍：平时，与看不到天空时。
const SCALE: u32 = 3;
/// 最高档的云边更细。它按深度跳过看不到云的格子，不用再缩小整张。
const FINE_SCALE: u32 = 2;
const HIDDEN_SCALE: u32 = 12;
/// 云影图的格式和边长。
pub(super) const SHADE: TextureFormat = TextureFormat::R8Unorm;
const SHADE_EDGE: u32 = 256;
/// 第 3 组里云占的编号：噪声、噪声取样、云图、云图取样、云影、环境贴图、图案的位置。
const BINDINGS: [u32; 7] = [2, 3, 4, 5, 7, 8, 9];

pub(super) struct Clouds {
    grains: grains::Grains,
    noise: TextureView,
    repeat: Sampler,
    clamp: Sampler,
    /// 画云图时云图本身不能又被绑着读，用它顶替。
    blank: TextureView,
    sheet: Option<([u32; 2], TextureView)>,
    pace: Option<TextureView>,
    /// 云影图，最高档才有。
    shade: Option<TextureView>,
    /// 天空加云的环境贴图，最高档才有。
    mirror: Option<Mirror>,
}

/// 第 3 组布局里云的部分。
pub(super) fn layout_entries() -> [BindGroupLayoutEntry; 7] {
    let entry = |i: usize, ty| BindGroupLayoutEntry {
        binding: BINDINGS[i],
        visibility: ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    let texture = |view_dimension| BindingType::Texture {
        sample_type: TextureSampleType::Float { filterable: true },
        view_dimension,
        multisampled: false,
    };
    let sampler = BindingType::Sampler(SamplerBindingType::Filtering);
    [
        entry(0, texture(TextureViewDimension::D3)),
        entry(1, sampler),
        entry(2, texture(TextureViewDimension::D2)),
        entry(3, sampler),
        entry(4, texture(TextureViewDimension::D2)),
        entry(5, texture(TextureViewDimension::D2)),
        entry(
            6,
            BindingType::Buffer {
                ty: BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: BufferSize::new(grains::Grains::BYTES),
            },
        ),
    ]
}

fn sheet(device: &Device, size: [u32; 2], format: TextureFormat) -> TextureView {
    let texture = device.create_texture(&TextureDescriptor {
        label: Some("cloud sheet"),
        size: Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    texture.create_view(&Default::default())
}

fn noise_texture(device: &Device, queue: &Queue, edge: u32, data: &[u8]) -> TextureView {
    let size = Extent3d {
        width: edge,
        height: edge,
        depth_or_array_layers: edge,
    };
    let texture = device.create_texture(&TextureDescriptor {
        label: Some("cloud noise"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D3,
        format: TextureFormat::Rg8Unorm,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        texture.as_image_copy(),
        data,
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(edge * 2),
            rows_per_image: Some(edge),
        },
        size,
    );
    texture.create_view(&Default::default())
}

impl Clouds {
    /// `real` 为假时只备占位图，`top` 表示另要云影图和环境贴图。噪声每个进程只算一次。
    pub fn new(device: &Device, queue: &Queue, real: bool, top: bool) -> Self {
        static NOISE: OnceLock<Vec<u8>> = OnceLock::new();
        let noise = if real {
            noise_texture(device, queue, noise::EDGE, NOISE.get_or_init(noise::bake))
        } else {
            noise_texture(device, queue, 1, &[0, 0])
        };
        let sampler = |mode| {
            device.create_sampler(&SamplerDescriptor {
                label: Some("clouds"),
                address_mode_u: mode,
                address_mode_v: mode,
                address_mode_w: mode,
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            })
        };
        Self {
            grains: grains::Grains::new(device),
            noise,
            repeat: sampler(AddressMode::Repeat),
            clamp: sampler(AddressMode::ClampToEdge),
            blank: sheet(device, [1, 1], SHEET),
            sheet: None,
            pace: None,
            shade: top.then(|| sheet(device, [SHADE_EDGE; 2], SHADE)),
            mirror: top.then(|| Mirror::new(device)),
        }
    }

    /// 每帧调用：云从世界开始飘了 `seconds` 秒。`origin` 是渲染原点，单位 4096 格。
    pub fn drift(&self, queue: &Queue, origin: [i64; 2], seconds: f64) {
        self.grains.write(queue, origin, seconds);
    }

    pub fn sheet(&self) -> Option<&TextureView> {
        self.sheet.as_ref().map(|(_, view)| view)
    }

    pub fn pace(&self) -> Option<&TextureView> {
        self.pace.as_ref()
    }

    pub fn shade(&self) -> Option<&TextureView> {
        self.shade.as_ref()
    }

    pub fn mirror(&self) -> Option<&Mirror> {
        self.mirror.as_ref()
    }

    /// 第 3 组里云的绑定。`drawing` 为真时给画云图的通道用。
    pub fn entries(&self, drawing: bool) -> [BindGroupEntry<'_>; 7] {
        let sheet = match &self.sheet {
            Some((_, view)) if !drawing => view,
            _ => &self.blank,
        };
        let shade = self.shade.as_ref().filter(|_| !drawing);
        let mirror = self.mirror.as_ref().filter(|_| !drawing).map(|m| &m.whole);
        [
            BindingResource::TextureView(&self.noise),
            BindingResource::Sampler(&self.repeat),
            BindingResource::TextureView(sheet),
            BindingResource::Sampler(&self.clamp),
            BindingResource::TextureView(shade.unwrap_or(&self.blank)),
            BindingResource::TextureView(mirror.unwrap_or(&self.blank)),
            self.grains.binding(),
        ]
        .into_iter()
        .zip(BINDINGS)
        .map(|(resource, binding)| BindGroupEntry { binding, resource })
        .collect::<Vec<_>>()
        .try_into()
        .expect("七项绑定")
    }
}

impl VoxelRenderer {
    /// 当前云图的尺寸；没画过云时为 `None`。供诊断和测试。
    pub fn cloud_sheet_size(&self) -> Option<[u32; 2]> {
        let sheet = self.shadow.as_ref()?.clouds.sheet.as_ref()?;
        Some(sheet.0)
    }

    /// 这一帧云的远近和快慢；没画云或不是最高档时为 `None`。
    pub(crate) fn cloud_pace(&self) -> Option<&TextureView> {
        let on = self.effects.has(Effects::CLOUDS);
        self.shadow.as_ref().filter(|_| on)?.clouds.pace()
    }

    /// 天空查询所在的渲染通道要带的查询集。
    pub(crate) fn sky_queries(&self) -> Option<&QuerySet> {
        self.sky_probe.set()
    }

    /// 主通道结束后调用。
    pub(crate) fn resolve_sky(&self, encoder: &mut CommandEncoder) {
        self.sky_probe.resolve(encoder);
    }

    /// 备好这一帧的云图，在 `prepare` 之后、主通道之前调用。`size` 是绘制尺寸。
    pub(crate) fn fit_clouds(&mut self, device: &Device, size: [u32; 2]) {
        self.sky_probe.disarm();
        if !self.effects.has(Effects::CLOUDS) || self.pipelines.clouds.is_none() {
            return;
        }
        let deferred = self.caps().deferred;
        let Some(shadow) = &mut self.shadow else {
            return;
        };
        let scale = if deferred {
            FINE_SCALE
        } else if self.sky_probe.begin_frame(device) {
            // 画面里一直没露出天空时只画很粗的云图；刚露出来的那几帧也有云可取。
            HIDDEN_SCALE
        } else {
            SCALE
        };
        let small = size.map(|v| v.div_ceil(scale));
        if shadow.clouds.sheet.as_ref().is_none_or(|s| s.0 != small) {
            shadow.clouds.sheet = Some((small, sheet(device, small, SHEET)));
            shadow.clouds.pace = deferred.then(|| sheet(device, small, PACE));
            self.layouts.bind_shadow(device, shadow);
        }
    }

    /// 画云图，在 [`Self::fit_clouds`] 之后、天空之前调用。最高档要读深度，
    /// 所以还得等不透明方块画完，又要赶在打光之前。
    pub(crate) fn draw_clouds(&self, encoder: &mut CommandEncoder) {
        if !self.effects.has(Effects::CLOUDS) {
            return;
        }
        let Some(shadow) = &self.shadow else {
            return;
        };
        let (Some((_, view)), Some(pipeline)) = (&shadow.clouds.sheet, &self.pipelines.clouds)
        else {
            return;
        };
        let target = |view| {
            Some(RenderPassColorAttachment {
                depth_slice: None,
                view,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::TRANSPARENT),
                    store: StoreOp::Store,
                },
            })
        };
        let targets = [Some(view), shadow.clouds.pace()];
        let targets: Vec<_> = targets.into_iter().flatten().map(target).collect();
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("clouds"),
            color_attachments: &targets,
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        if self.caps().deferred {
            let Some(geometry) = &self.geometry else {
                return;
            };
            pass.set_bind_group(0, &self.groups[0], &[]);
            pass.set_bind_group(1, &geometry.group, &[]);
        } else {
            for (i, group) in self.groups.iter().enumerate() {
                pass.set_bind_group(i as u32, group, &[]);
            }
        }
        pass.set_bind_group(3, &shadow.cloud_group, &[]);
        pass.draw(0..3, 0..1);
    }
}
