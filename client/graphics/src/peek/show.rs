//! 把一张贴图换算成颜色铺到窗口。
use super::{Show, HEAT};
use wgpu::*;

/// 着色器的 `How`。
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct How {
    window: [f32; 4],
    kind: [u32; 4],
    heat: [[f32; 4]; HEAT.len()],
}

/// 单采样和多重采样的来源各一条管线。
pub(super) struct Screen {
    pipelines: [RenderPipeline; 2],
    how: Buffer,
    srgb: bool,
}

/// 窗口尺寸和近、远裁剪面。
pub(super) struct Window {
    pub size: [u32; 2],
    pub near: f32,
    pub far: f32,
}

/// 单采样和多重采样两份源码。
pub(super) fn sources() -> [String; 2] {
    let source = include_str!("../peek.wgsl");
    let many = source.replace("texture_2d<f32>", "texture_multisampled_2d<f32>");
    [source.to_owned(), many]
}

impl Screen {
    pub fn new(device: &Device, format: TextureFormat) -> Self {
        let [source, many] = sources();
        let make = |source: &str, multisampled: bool| {
            let module = device.create_shader_module(ShaderModuleDescriptor {
                label: Some("peek"),
                source: ShaderSource::Wgsl(source.into()),
            });
            let entry = |binding, ty| BindGroupLayoutEntry {
                binding,
                visibility: ShaderStages::VERTEX_FRAGMENT,
                ty,
                count: None,
            };
            let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
                label: Some("peek"),
                entries: &[
                    // 不过滤的浮点贴图，颜色和深度都接得上。
                    entry(
                        0,
                        BindingType::Texture {
                            sample_type: TextureSampleType::Float { filterable: false },
                            view_dimension: TextureViewDimension::D2,
                            multisampled,
                        },
                    ),
                    entry(
                        1,
                        BindingType::Buffer {
                            ty: BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                    ),
                ],
            });
            let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some("peek"),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            });
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("peek"),
                layout: Some(&layout),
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
                    targets: &[Some(format.into())],
                    compilation_options: Default::default(),
                }),
                cache: None,
                multiview_mask: None,
            })
        };
        Self {
            pipelines: [make(&source, false), make(&many, true)],
            how: device.create_buffer(&BufferDescriptor {
                label: Some("peek"),
                size: std::mem::size_of::<How>() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            srgb: format.is_srgb(),
        }
    }

    pub fn draw(
        &self,
        (device, queue): (&Device, &Queue),
        encoder: &mut CommandEncoder,
        (from, show): (&TextureView, Show),
        window: &Window,
        to: &TextureView,
    ) {
        let texture = from.texture();
        let (kind, channel) = show.code();
        let [w, h] = window.size.map(|v| v as f32);
        let how = How {
            window: [w, h, window.near, window.far],
            kind: [
                kind,
                channel,
                self.srgb.into(),
                texture.format().is_srgb().into(),
            ],
            heat: HEAT.map(|c| [c[0], c[1], c[2], 255].map(|v| f32::from(v) / 255.)),
        };
        queue.write_buffer(&self.how, 0, bytemuck::bytes_of(&how));
        let pipeline = &self.pipelines[usize::from(texture.sample_count() > 1)];
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("peek"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(from),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: self.how.as_entire_binding(),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("peek"),
            color_attachments: &[Some(RenderPassColorAttachment {
                depth_slice: None,
                view: to,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}
