use crate::geometry::{Camera, LAYOUTS};
use wgpu::*;

pub const DEPTH: TextureFormat = TextureFormat::Depth32Float;

/// 场景画到哪种贴图上：颜色格式和采样数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Output {
    pub format: TextureFormat,
    pub samples: u32,
}

/// 着色器写颜色的方式，编号与各 WGSL 里的判断一致。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    /// 显示空间，直接写。
    Display = 0,
    /// 目标会自己做 sRGB 编码，先换算再写。
    Srgb = 1,
    /// 线性亮度，色调映射留给 [`crate::post`]。
    Linear = 2,
}

/// 随输出变化的管线。
pub struct PassSet {
    pub sky: RenderPipeline,
    pub terrain: RenderPipeline,
    /// 同 `terrain`，只画水面以上的部分，给水中倒影。
    pub above: RenderPipeline,
}

/// 编译 [`PassSet`] 要用的着色器和布局，可复制到工作线程。
#[derive(Clone)]
pub struct PassLayouts {
    shader: ShaderModule,
    sky: PipelineLayout,
    terrain: PipelineLayout,
}

/// 老场景阴影图的边长。
const SHADOW_SIZE: u32 = 2048;

pub struct Passes {
    pub layouts: PassLayouts,
    pub depth: RenderPipeline,
    pub camera: Buffer,
    pub global: BindGroup,
    /// 两张水中倒影各自的相机。
    pub mirrored: [(Buffer, BindGroup); 2],
    pub sampling: BindGroup,
    /// 老场景的阴影图。
    pub shadow: TextureView,
    shadow_inputs: (BindGroupLayout, Sampler),
}

impl Passes {
    pub fn new(device: &Device) -> Self {
        let shader = device.create_shader_module(include_wgsl!("scene.wgsl"));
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
        let view = |_| {
            let camera = device.create_buffer(&BufferDescriptor {
                label: Some("camera"),
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                size: std::mem::size_of::<Camera>() as u64,
                mapped_at_creation: false,
            });
            let group = device.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &uniforms,
                entries: &[BindGroupEntry {
                    binding: 0,
                    resource: camera.as_entire_binding(),
                }],
            });
            (camera, group)
        };
        let (camera, global) = view(0);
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
        let shadow_inputs = (bindings, sampler);
        let (shadow, sampling) = shadow_map(device, &shadow_inputs, 1);
        let layout = |groups: &[Option<&BindGroupLayout>]| {
            device.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let layouts = PassLayouts {
            sky: layout(&[Some(&uniforms)]),
            terrain: layout(&[Some(&uniforms), Some(&shadow_inputs.0)]),
            shader,
        };
        Self {
            depth: layouts.pipeline(device, "depth", None, &layouts.sky, None),
            layouts,
            global,
            mirrored: [1, 2].map(view),
            sampling,
            camera,
            shadow,
            shadow_inputs,
        }
    }

    /// 有东西要投影时把阴影图换成正常大小。游戏里的方块另有阴影图，这一张平时是空的：
    /// 空图多大读出来都是全亮，所以先只建一个像素。
    pub fn fit_shadow(&mut self, device: &Device, casting: bool) {
        if casting && self.shadow.texture().width() < SHADOW_SIZE {
            (self.shadow, self.sampling) = shadow_map(device, &self.shadow_inputs, SHADOW_SIZE);
        }
    }
}

fn shadow_map(
    device: &Device,
    (layout, sampler): &(BindGroupLayout, Sampler),
    size: u32,
) -> (TextureView, BindGroup) {
    let output = Output {
        format: DEPTH,
        samples: 1,
    };
    let usage = TextureUsages::TEXTURE_BINDING;
    let view = crate::targets::texture(device, "sunlight", [size; 2], output, usage)
        .create_view(&Default::default());
    let group = device.create_bind_group(&BindGroupDescriptor {
        label: None,
        layout,
        entries: &[
            BindGroupEntry {
                binding: 0,
                resource: BindingResource::TextureView(&view),
            },
            BindGroupEntry {
                binding: 1,
                resource: BindingResource::Sampler(sampler),
            },
        ],
    });
    (view, group)
}

impl PassLayouts {
    pub fn build(&self, device: &Device, output: Output) -> PassSet {
        let out = Some(output);
        PassSet {
            sky: self.pipeline(device, "sky", Some("air"), &self.sky, out),
            terrain: self.pipeline(device, "world", Some("shade"), &self.terrain, out),
            above: self.pipeline(device, "world", Some("shade_above"), &self.terrain, out),
        }
    }

    fn pipeline(
        &self,
        device: &Device,
        name: &str,
        pixel: Option<&str>,
        layout: &PipelineLayout,
        output: Option<Output>,
    ) -> RenderPipeline {
        let sky = name == "sky";
        let targets: Vec<_> = output.iter().map(|o| Some(o.format.into())).collect();
        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(name),
            layout: Some(layout),
            vertex: VertexState {
                module: &self.shader,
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
                count: output.map_or(1, |o| o.samples),
                ..Default::default()
            },
            fragment: pixel.map(|entry| FragmentState {
                module: &self.shader,
                entry_point: Some(entry),
                targets: &targets,
                compilation_options: Default::default(),
            }),
            cache: None,
            multiview_mask: None,
        })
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
