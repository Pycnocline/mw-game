//! 最高档的环境贴图：每帧把天空和云画成一小张全景，再逐级抹糊，反光的面按粗糙程度取一级。
//! 着色器在 `shaders/top/mirror.wgsl` 和 `shaders/top/mirror_blur.wgsl`。
use super::effects::Effects;
use super::VoxelRenderer;
use wgpu::*;

pub(super) const FORMAT: TextureFormat = TextureFormat::Rgba16Float;
const SIZE: [u32; 2] = [192, 96];
/// 与着色器的 `MIRROR_LEVELS` 一致。
const LEVELS: u32 = 6;

pub(super) struct Mirror {
    /// 全部各级，给反光的面取。
    pub whole: TextureView,
    levels: Vec<TextureView>,
    blur: RenderPipeline,
    /// 第 k 组读第 k 级，画第 k+1 级。
    groups: Vec<BindGroup>,
}

impl Mirror {
    pub fn new(device: &Device) -> Self {
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("sky mirror"),
            size: Extent3d {
                width: SIZE[0],
                height: SIZE[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: LEVELS,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let levels: Vec<_> = (0..LEVELS)
            .map(|k| {
                texture.create_view(&TextureViewDescriptor {
                    base_mip_level: k,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let module = device.create_shader_module(include_wgsl!("shaders/top/mirror_blur.wgsl"));
        let blur = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("sky mirror"),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("fs"),
                targets: &[Some(FORMAT.into())],
                compilation_options: Default::default(),
            }),
            cache: None,
            multiview_mask: None,
        });
        let sampler = device.create_sampler(&SamplerDescriptor {
            label: Some("sky mirror"),
            // 横向是一整圈，首尾相接。
            address_mode_u: AddressMode::Repeat,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        let groups = levels[..levels.len() - 1]
            .iter()
            .map(|finer| {
                device.create_bind_group(&BindGroupDescriptor {
                    label: Some("sky mirror"),
                    layout: &blur.get_bind_group_layout(0),
                    entries: &[
                        BindGroupEntry {
                            binding: 0,
                            resource: BindingResource::TextureView(finer),
                        },
                        BindGroupEntry {
                            binding: 1,
                            resource: BindingResource::Sampler(&sampler),
                        },
                    ],
                })
            })
            .collect();
        Self {
            whole: texture.create_view(&Default::default()),
            levels,
            blur,
            groups,
        }
    }
}

impl VoxelRenderer {
    /// 画这一帧的环境贴图，在 `paint_heavens` 之后、打光之前调用。
    pub(crate) fn draw_mirror(&self, encoder: &mut CommandEncoder) {
        let Some(shadow) = self
            .shadow
            .as_ref()
            .filter(|_| self.effects.has(Effects::SKY))
        else {
            return;
        };
        let (Some(mirror), Some(pipeline)) = (shadow.clouds.mirror(), &self.pipelines.mirror)
        else {
            return;
        };
        let mut pass = super::air::begin(encoder, &mirror.levels[0], LoadOp::Clear(Color::BLACK));
        pass.set_pipeline(pipeline);
        for (i, group) in self.groups.iter().enumerate() {
            pass.set_bind_group(i as u32, group, &[]);
        }
        pass.set_bind_group(3, &shadow.cloud_group, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        for (group, level) in mirror.groups.iter().zip(&mirror.levels[1..]) {
            let load = LoadOp::Clear(Color::BLACK);
            crate::post::fill(encoder, &mirror.blur, group, level, load);
        }
    }
}
