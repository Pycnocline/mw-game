//! 裂纹叠加层的显卡资源：10 层贴图数组、管线与顶点缓冲。

use super::fallback;
use crate::pipeline::{Output, DEPTH};
use mw_scene::scene::crack::CRACK_STAGES;
use wgpu::*;

pub(super) const SOURCE: &str = concat!(
    include_str!("../shaders/frame.wgsl"),
    include_str!("../shaders/crack.wgsl")
);

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Vertex {
    pub pos: [f32; 3],
    pub uv: [f32; 2],
    pub light: [f32; 2],
    pub stage: u32,
}

pub(super) struct Parts {
    module: ShaderModule,
    group_layout: BindGroupLayout,
    layout: PipelineLayout,
    sampler: Sampler,
    pub group: BindGroup,
    pub vertex_buf: Option<Buffer>,
    pub index_buf: Option<Buffer>,
    pub pipeline: Option<(Output, RenderPipeline)>,
}

impl Parts {
    pub(super) fn new(device: &Device, queue: &Queue, globals: &Buffer) -> Self {
        let group_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("crack"),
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
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 2,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&SamplerDescriptor {
            label: Some("crack"),
            mag_filter: FilterMode::Nearest,
            min_filter: FilterMode::Nearest,
            mipmap_filter: MipmapFilterMode::Nearest,
            address_mode_u: AddressMode::ClampToEdge,
            address_mode_v: AddressMode::ClampToEdge,
            ..Default::default()
        });
        let view = upload_array(device, queue, 16, &fallback::layers());
        let group = make_group(device, &group_layout, globals, &view, &sampler);
        let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("crack"),
            bind_group_layouts: &[Some(&group_layout)],
            immediate_size: 0,
        });
        Self {
            module: device.create_shader_module(ShaderModuleDescriptor {
                label: Some("crack"),
                source: ShaderSource::Wgsl(SOURCE.into()),
            }),
            group_layout,
            layout,
            sampler,
            group,
            vertex_buf: None,
            index_buf: None,
            pipeline: None,
        }
    }

    pub(super) fn set_textures(
        &mut self,
        device: &Device,
        queue: &Queue,
        globals: &Buffer,
        size: u32,
        layers: &[Vec<u8>],
    ) {
        let view = upload_array(device, queue, size, layers);
        self.group = make_group(device, &self.group_layout, globals, &view, &self.sampler);
    }

    pub(super) fn write_mesh(
        &mut self,
        device: &Device,
        queue: &Queue,
        vertices: &[Vertex],
        indices: &[u32],
    ) {
        ensure_buf(
            device,
            queue,
            &mut self.vertex_buf,
            "crack vb",
            BufferUsages::VERTEX,
            bytemuck::cast_slice(vertices),
        );
        ensure_buf(
            device,
            queue,
            &mut self.index_buf,
            "crack ib",
            BufferUsages::INDEX,
            bytemuck::cast_slice(indices),
        );
    }

    pub(super) fn build(&self, device: &Device, output: Output) -> RenderPipeline {
        let attrs = vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32x2, 3 => Uint32];
        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("crack"),
            layout: Some(&self.layout),
            vertex: VertexState {
                module: &self.module,
                entry_point: Some("crack_vs"),
                buffers: &[VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: VertexStepMode::Vertex,
                    attributes: &attrs,
                }],
                compilation_options: Default::default(),
            },
            primitive: PrimitiveState {
                cull_mode: Some(Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(false),
                depth_compare: Some(CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: DepthBiasState {
                    constant: -2,
                    slope_scale: -1.0,
                    clamp: 0.0,
                },
            }),
            multisample: MultisampleState {
                count: output.samples,
                ..Default::default()
            },
            fragment: Some(FragmentState {
                module: &self.module,
                entry_point: Some("crack_fs"),
                targets: &[Some(ColorTargetState {
                    format: output.format,
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::COLOR,
                })],
                compilation_options: Default::default(),
            }),
            cache: None,
            multiview_mask: None,
        })
    }
}

fn make_group(
    device: &Device,
    layout: &BindGroupLayout,
    globals: &Buffer,
    view: &TextureView,
    sampler: &Sampler,
) -> BindGroup {
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("crack"),
        layout,
        entries: &[
            BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            },
            BindGroupEntry {
                binding: 1,
                resource: BindingResource::TextureView(view),
            },
            BindGroupEntry {
                binding: 2,
                resource: BindingResource::Sampler(sampler),
            },
        ],
    })
}

fn ensure_buf(
    device: &Device,
    queue: &Queue,
    slot: &mut Option<Buffer>,
    label: &str,
    usage: BufferUsages,
    bytes: &[u8],
) {
    let need = bytes.len().max(64) as u64;
    if slot.as_ref().is_none_or(|b| b.size() < need) {
        *slot = Some(device.create_buffer(&BufferDescriptor {
            label: Some(label),
            size: need.next_power_of_two(),
            usage: usage | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }));
    }
    if let Some(buf) = slot.as_ref() {
        queue.write_buffer(buf, 0, bytes);
    }
}

fn upload_array(device: &Device, queue: &Queue, size: u32, layers: &[Vec<u8>]) -> TextureView {
    let texture = device.create_texture(&TextureDescriptor {
        label: Some("crack stages"),
        size: Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: CRACK_STAGES as u32,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8Unorm,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (layer, pixels) in layers.iter().enumerate() {
        queue.write_texture(
            TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: Origin3d {
                    x: 0,
                    y: 0,
                    z: layer as u32,
                },
                aspect: TextureAspect::All,
            },
            pixels,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size * 4),
                rows_per_image: Some(size),
            },
            Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
        );
    }
    texture.create_view(&TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..Default::default()
    })
}
