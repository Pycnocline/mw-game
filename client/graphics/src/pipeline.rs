use crate::geometry::{Camera, LAYOUTS};
use wgpu::*;

pub const DEPTH: TextureFormat = TextureFormat::Depth32Float;

/// 场景画到哪种贴图上：颜色格式和采样数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Output {
    pub format: TextureFormat,
    pub samples: u32,
}

pub struct Passes {
    pub sky: RenderPipeline,
    pub terrain: RenderPipeline,
    pub depth: RenderPipeline,
    pub camera: Buffer,
    pub global: BindGroup,
    pub sampling: BindGroup,
    pub shadow: TextureView,
}

pub fn attachment(
    device: &Device,
    size: [u32; 2],
    format: TextureFormat,
    samples: u32,
    read: bool,
) -> TextureView {
    let usage = TextureUsages::RENDER_ATTACHMENT
        | if read {
            TextureUsages::TEXTURE_BINDING
        } else {
            TextureUsages::empty()
        };
    device
        .create_texture(&TextureDescriptor {
            label: Some("attachment"),
            size: Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: samples,
            dimension: TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

impl Passes {
    pub fn new(device: &Device, format: TextureFormat, samples: u32) -> Self {
        let shader = device.create_shader_module(include_wgsl!("scene.wgsl"));
        let camera = device.create_buffer(&BufferDescriptor {
            label: Some("camera"),
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            size: std::mem::size_of::<Camera>() as u64,
            mapped_at_creation: false,
        });
        let uniforms = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: None,
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::VERTEX_FRAGMENT,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let global = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &uniforms,
            entries: &[BindGroupEntry {
                binding: 0,
                resource: camera.as_entire_binding(),
            }],
        });
        let shadow = attachment(device, [2048; 2], DEPTH, 1, true);
        let sampler = device.create_sampler(&SamplerDescriptor {
            compare: Some(CompareFunction::LessEqual),
            min_filter: FilterMode::Linear,
            mag_filter: FilterMode::Linear,
            ..Default::default()
        });
        let bindings = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::FRAGMENT,
                    count: None,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Depth,
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    count: None,
                    ty: BindingType::Sampler(SamplerBindingType::Comparison),
                },
            ],
        });
        let sampling = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &bindings,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&shadow),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Sampler(&sampler),
                },
            ],
        });
        let make = |name: &str, pixel: Option<&str>, groups: &[Option<&BindGroupLayout>]| {
            let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: groups,
                immediate_size: 0,
            });
            let sky = name == "sky";
            let targets = [Some(format.into())];
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(name),
                layout: Some(&layout),
                vertex: VertexState {
                    module: &shader,
                    entry_point: Some(name),
                    buffers: if sky { &[] } else { LAYOUTS },
                    compilation_options: Default::default(),
                },
                primitive: PrimitiveState {
                    cull_mode: Some(Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(!sky),
                    depth_compare: Some(if sky {
                        CompareFunction::Always
                    } else {
                        CompareFunction::LessEqual
                    }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: MultisampleState {
                    count: if pixel.is_none() { 1 } else { samples },
                    ..Default::default()
                },
                fragment: pixel.map(|entry| FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    targets: &targets,
                    compilation_options: Default::default(),
                }),
                cache: None,
                multiview_mask: None,
            })
        };
        Self {
            sky: make("sky", Some("air"), &[Some(&uniforms)]),
            terrain: make("world", Some("shade"), &[Some(&uniforms), Some(&bindings)]),
            depth: make("depth", None, &[Some(&uniforms)]),
            global,
            sampling,
            camera,
            shadow,
        }
    }
}

pub fn depth_attachment(
    view: &TextureView,
    store: StoreOp,
) -> Option<RenderPassDepthStencilAttachment<'_>> {
    Some(RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(Operations {
            load: LoadOp::Clear(1.),
            store,
        }),
        stencil_ops: None,
    })
}
