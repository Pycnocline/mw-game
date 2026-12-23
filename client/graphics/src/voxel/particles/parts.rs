//! 通用粒子 GPU 通道的管线与缓冲资源（从 `particles.rs` 拆分以保持单文件精简）。

use super::atlas;
use crate::pipeline::{Output, DEPTH};
use crate::voxel::textures::TileArray;
use wgpu::*;

pub(super) const SOURCE: &str = concat!(
    include_str!("../shaders/frame.wgsl"),
    include_str!("../shaders/particles.wgsl")
);

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Instance {
    pub pos_size: [f32; 4],
    pub uv_rect: [f32; 4],
    pub color: [f32; 4],
    pub meta: [u32; 4],
}

pub(super) struct Parts {
    module: ShaderModule,
    layout: PipelineLayout,
    group: BindGroup,
    buffer: Option<Buffer>,
    pub color: Option<(Output, RenderPipeline)>,
    pub mask: Option<RenderPipeline>,
}

impl Parts {
    pub(super) fn new(device: &Device, queue: &Queue, globals: &Buffer, tiles: &TileArray) -> Self {
        let tex_entry = |binding| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Texture {
                sample_type: TextureSampleType::Float { filterable: true },
                view_dimension: TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        };
        let samp_entry = |binding| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Sampler(SamplerBindingType::Filtering),
            count: None,
        };
        let group_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("particles"),
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::VERTEX_FRAGMENT,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                tex_entry(1),
                tex_entry(2),
                samp_entry(3),
                tex_entry(4),
                samp_entry(5),
            ],
        });
        let sprites = atlas::create_sprite_array(device, queue);
        let sprite_sampler = device.create_sampler(&SamplerDescriptor {
            label: Some("particle sprites"),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            address_mode_u: AddressMode::ClampToEdge,
            address_mode_v: AddressMode::ClampToEdge,
            ..Default::default()
        });
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("particles"),
            layout: &group_layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: globals.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(&tiles.views[0]),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::TextureView(&tiles.views[1]),
                },
                BindGroupEntry {
                    binding: 3,
                    resource: BindingResource::Sampler(&tiles.sampler),
                },
                BindGroupEntry {
                    binding: 4,
                    resource: BindingResource::TextureView(&sprites),
                },
                BindGroupEntry {
                    binding: 5,
                    resource: BindingResource::Sampler(&sprite_sampler),
                },
            ],
        });
        Self {
            module: device.create_shader_module(ShaderModuleDescriptor {
                label: Some("particles"),
                source: ShaderSource::Wgsl(SOURCE.into()),
            }),
            layout: device.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some("particles"),
                bind_group_layouts: &[Some(&group_layout)],
                immediate_size: 0,
            }),
            group,
            buffer: None,
            color: None,
            mask: None,
        }
    }

    pub(super) fn upload(&mut self, device: &Device, queue: &Queue, instances: &[Instance]) {
        let bytes: &[u8] = bytemuck::cast_slice(instances);
        let need = bytes.len().max(64) as u64;
        if self.buffer.as_ref().is_none_or(|b| b.size() < need) {
            self.buffer = Some(device.create_buffer(&BufferDescriptor {
                label: Some("particle instances"),
                size: need.next_power_of_two(),
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        if let Some(buf) = self.buffer.as_ref() {
            queue.write_buffer(buf, 0, bytes);
        }
    }

    pub(super) fn pipeline(
        &self,
        device: &Device,
        entry: &str,
        samples: u32,
        targets: &[Option<ColorTargetState>],
    ) -> RenderPipeline {
        let attrs =
            vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Uint32x4];
        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(entry),
            layout: Some(&self.layout),
            vertex: VertexState {
                module: &self.module,
                entry_point: Some("particle_vs"),
                buffers: &[VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance>() as u64,
                    step_mode: VertexStepMode::Instance,
                    attributes: &attrs,
                }],
                compilation_options: Default::default(),
            },
            primitive: PrimitiveState {
                topology: PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: Some(DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(false),
                depth_compare: Some(CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: MultisampleState {
                count: samples,
                ..Default::default()
            },
            fragment: Some(FragmentState {
                module: &self.module,
                entry_point: Some(entry),
                targets,
                compilation_options: Default::default(),
            }),
            cache: None,
            multiview_mask: None,
        })
    }

    pub(super) fn draw(&self, pass: &mut RenderPass<'_>, pipeline: &RenderPipeline, count: u32) {
        let Some(buf) = self.buffer.as_ref() else {
            return;
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_vertex_buffer(0, buf.slice(..));
        pass.draw(0..4, 0..count);
    }
}
