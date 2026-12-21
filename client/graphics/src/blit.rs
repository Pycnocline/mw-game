//! 全屏放大通道：把场景贴图铺到窗口贴图上。
use wgpu::*;

pub struct Blit {
    layout: BindGroupLayout,
    sampler: Sampler,
    /// 场景与窗口格式相同时用。
    same: RenderPipeline,
    /// 场景是显示空间的宽格式时用。
    wide: RenderPipeline,
}

impl Blit {
    pub fn new(device: &Device, format: TextureFormat) -> Self {
        let module = device.create_shader_module(include_wgsl!("blit.wgsl"));
        let entry = |binding, ty| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("blit"),
            entries: &[
                entry(
                    0,
                    BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(1, BindingType::Sampler(SamplerBindingType::Filtering)),
            ],
        });
        let pipelines = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("blit"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let make = |to_linear: bool| {
            let constants = [("to_linear", f64::from(u8::from(to_linear)))];
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("blit"),
                layout: Some(&pipelines),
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
                    compilation_options: PipelineCompilationOptions {
                        constants: &constants,
                        ..Default::default()
                    },
                }),
                cache: None,
                multiview_mask: None,
            })
        };
        Self {
            sampler: device.create_sampler(&SamplerDescriptor {
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..Default::default()
            }),
            same: make(false),
            wide: make(format.is_srgb()),
            layout,
        }
    }

    /// 记录一次放大。`wide` 表示源图是显示空间的宽格式。
    pub fn draw(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        from: &TextureView,
        to: &TextureView,
        wide: bool,
    ) {
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("blit"),
            layout: &self.layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(from),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("blit"),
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
        pass.set_pipeline(if wide { &self.wide } else { &self.same });
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}
