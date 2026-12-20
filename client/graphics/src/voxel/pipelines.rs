//! Pipeline and bind-group construction for the chunk renderer.
use super::pack::ShaderPack;
use super::shadow::{self, Shadow};
use super::textures::{TileArray, TileSet};
use super::{Globals, INITIAL_DRAWN_CAP, MAX_SHADOW, ORIGIN_BYTES};
use crate::pipeline::DEPTH;
use mw_scene::voxel::vertex::VERTEX_BYTES;
use wgpu::*;

pub(super) struct Built {
    pub opaque: RenderPipeline,
    pub translucent: RenderPipeline,
    pub sky: RenderPipeline,
    pub globals: Buffer,
    pub origins: Buffer,
    pub origin_layout: BindGroupLayout,
    pub shadow_origins: Buffer,
    pub shadow_origin_group: BindGroup,
    pub dynamic_origin_group: BindGroup,
    pub groups: [BindGroup; 3],
    pub shadow: Option<Shadow>,
}

pub(super) fn build(
    device: &Device,
    queue: &Queue,
    format: TextureFormat,
    samples: u32,
    tiles: &TileSet,
    pack: &ShaderPack,
) -> Result<Built, String> {
    let validation = device.push_error_scope(ErrorFilter::Validation);
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: Some("voxel"),
        source: ShaderSource::Wgsl(pack.source.as_str().into()),
    });
    let uniform = |binding: u32, dynamic: bool, stage: ShaderStages| BindGroupLayoutEntry {
        binding,
        visibility: stage,
        ty: BindingType::Buffer {
            ty: BufferBindingType::Uniform,
            has_dynamic_offset: dynamic,
            min_binding_size: None,
        },
        count: None,
    };
    let both = ShaderStages::VERTEX_FRAGMENT;
    let layout_of = |entries: &[BindGroupLayoutEntry]| {
        device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: None,
            entries,
        })
    };
    let globals_layout = layout_of(&[uniform(0, false, both)]);
    let tiles_layout = layout_of(&[
        BindGroupLayoutEntry {
            binding: 0,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Texture {
                sample_type: TextureSampleType::Float { filterable: true },
                view_dimension: TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        },
        BindGroupLayoutEntry {
            binding: 1,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Sampler(SamplerBindingType::Filtering),
            count: None,
        },
    ]);
    let origin_layout = layout_of(&[BindGroupLayoutEntry {
        binding: 0,
        visibility: ShaderStages::VERTEX,
        ty: BindingType::Buffer {
            ty: BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }]);
    let globals = device.create_buffer(&BufferDescriptor {
        label: Some("voxel globals"),
        size: std::mem::size_of::<Globals>() as u64,
        usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let origins = device.create_buffer(&BufferDescriptor {
        label: Some("chunk origins"),
        size: ORIGIN_BYTES * INITIAL_DRAWN_CAP as u64,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let shadow_origins = device.create_buffer(&BufferDescriptor {
        label: Some("shadow chunk origins"),
        size: ORIGIN_BYTES * MAX_SHADOW as u64,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let shadow_origin_group =
        super::gpu_buf::origin_bind_group(device, &origin_layout, &shadow_origins);
    let dynamic_origin = device.create_buffer(&BufferDescriptor {
        label: Some("dynamic zero origin"),
        size: ORIGIN_BYTES,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&dynamic_origin, 0, bytemuck::cast_slice(&[0.0f32; 4]));
    let dynamic_origin_group =
        super::gpu_buf::origin_bind_group(device, &origin_layout, &dynamic_origin);
    let array = TileArray::new(device, queue, tiles);
    let groups = [
        device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &globals_layout,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            }],
        }),
        device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &tiles_layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&array.view),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Sampler(&array.sampler),
                },
            ],
        }),
        device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &origin_layout,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: origins.as_entire_binding(),
            }],
        }),
    ];
    let sky_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&globals_layout)],
        immediate_size: 0,
    });
    let pass_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[
            Some(&globals_layout),
            Some(&tiles_layout),
            Some(&origin_layout),
        ],
        immediate_size: 0,
    });
    let shadow_layout = shadow::layout(device);
    let high = pack.tier == super::pack::Tier::High;
    let high_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[
            Some(&globals_layout),
            Some(&tiles_layout),
            Some(&origin_layout),
            Some(&shadow_layout),
        ],
        immediate_size: 0,
    });
    let world_layout = if high { &high_layout } else { &pass_layout };
    let attributes = [
        VertexAttribute {
            format: VertexFormat::Float32x3,
            offset: 0,
            shader_location: 0,
        },
        VertexAttribute {
            format: VertexFormat::Uint8x4,
            offset: 12,
            shader_location: 1,
        },
        VertexAttribute {
            format: VertexFormat::Uint8x4,
            offset: 16,
            shader_location: 2,
        },
    ];
    let buffers = [VertexBufferLayout {
        array_stride: VERTEX_BYTES as u64,
        step_mode: VertexStepMode::Vertex,
        attributes: &attributes,
    }];
    let make =
        |label: &str, layout: &PipelineLayout, vs: &str, fs: &str, blend: bool, sky: bool| {
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: VertexState {
                    module: &module,
                    entry_point: Some(vs),
                    buffers: if sky { &[] } else { &buffers },
                    compilation_options: Default::default(),
                },
                primitive: PrimitiveState {
                    cull_mode: (!blend && !sky).then_some(Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(!blend && !sky),
                    depth_compare: Some(if sky {
                        CompareFunction::Always
                    } else {
                        CompareFunction::LessEqual
                    }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: MultisampleState {
                    count: samples,
                    ..Default::default()
                },
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    targets: &[Some(ColorTargetState {
                        format,
                        blend: blend.then_some(BlendState::ALPHA_BLENDING),
                        write_mask: ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                cache: None,
                multiview_mask: None,
            })
        };
    let opaque = make("voxel opaque", world_layout, "vs", "opaque", false, false);
    let translucent = make(
        "voxel translucent",
        world_layout,
        "vs",
        "translucent",
        true,
        false,
    );
    let shadow = shadow::create(
        device,
        &module,
        &shadow_layout,
        &pass_layout,
        &buffers,
        pack,
    );
    let sky = make("voxel sky", &sky_layout, "sky_vs", "sky_fs", false, true);
    if let Some(e) = pollster::block_on(validation.pop()) {
        return Err(e.to_string());
    }
    Ok(Built {
        opaque,
        translucent,
        sky,
        globals,
        origins,
        origin_layout,
        shadow_origins,
        shadow_origin_group,
        dynamic_origin_group,
        groups,
        shadow,
    })
}
